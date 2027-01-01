//! The command layer: one [`Session`] owns a machine and answers [`Command`]s with plain data.
//!
//! Every front end (the `eec-bench` JSON CLI now; an MCP server and the UI later) drives the
//! emulator through [`Session::execute`], so they cannot drift apart
//! (`docs/plans/definition-workbench.md`, design principle 1). The core stays dependency-free:
//! a [`Value`] is numbers, strings, lists and ordered maps, and the front end serialises it.
//!
//! What a session holds:
//! - the loaded image (kept untouched) and the machine built from it ([`Cpu`]);
//! - the plant: nothing, the strategy's bench, or the engine simulator ([`Plant`]);
//! - a [`TableCursor`] that sees every instruction before it runs, so lookups are recorded;
//! - the harness inputs (A/D counts, HSI pin levels, square waves such as PIP), which survive a
//!   reset;
//! - the calibration edits made with `poke_cal`, each with its old and new bytes;
//! - a bounded history of the module's outputs (LSO port changes, HSO commands);
//! - named snapshots of all of the above;
//! - the command log: every state-changing command since the load, as [`Command::to_value`]
//!   writes it, so a front end can save it and replay it into a fresh session.
//!
//! Invariants:
//! - **The ROM in the machine is always the loaded image plus the edit record.** A reset rebuilds
//!   the machine from the image and re-applies the edits; a snapshot carries the edit record with
//!   it, so a restore puts the ROM and the record back together.
//! - **Deterministic.** The same commands from the same image give identical responses. Maps keep
//!   their insertion order, no response carries wall-clock time, and non-finite numbers become
//!   [`Value::Null`]. The command log replayed from the same image gives the same machine.
//! - **Errors are values.** A bad argument or a command that does not apply returns `Err(text)`;
//!   nothing panics on input.
//!
//! Strategy guard: the image's identity ([`identity::identify`]) is computed once per load and
//! matched against the session's strategy ledgers ([`Registry::match_image`]; none until the
//! front end loads a library folder: no ledger is compiled in). Only a ledger verified for the image's strategy
//! key applies; its profile's capabilities gate the strategy-specific features (the Keep-Alive
//! Memory range for `key_cycle`, the module's readings and trouble codes, the bench and engine
//! plants), so the RAM addresses and pins these features use are the ledger's for every image
//! they apply to. A feature whose capability the image's ledger lacks is refused with one text
//! (`Registry::refusal`). An image whose code is close to a ledger's strategy (a patched copy such
//! as A9L2) is reported as related by `info` and `definition`, and gets none of them.
//! A stub ledger (identity, members, vehicles and features, no capability) names the image's
//! strategy and gates nothing; the definition match is computed as if it were absent. The
//! queries [`Session::strategies_value`] and [`Session::strategy_value`] list and describe every
//! strategy of the registry, with or without an image.
//!
//! The DCL link (`docs/plans/dcl.md`): with a DCL profile (`[dcl]`, capability `dcl`),
//! `dcl_attach` fits the CART on the module and plugs a host into its wire ([`crate::dcl`]); the
//! `dcl_*` commands then talk to the strategy as a tester would (handshake, raw messages,
//! commands, PID values with their units, codes, KOEO and KOER, decoded through the profile). The link lives
//! in the session state, so snapshots and replays carry it, and the client runs the machine
//! through the same loop as `run` (plant, table cursor, output harvest).

use crate::bus65::LsiModel;
use crate::cpu::Cpu;
use crate::dcl::{self, BlockRec, Dcl, DclError, Numberless, Plan, Slot, Token};
use crate::engine::{DashboardReadings, Control, EngineMode, EngineSim, IgnitionChoice};
use crate::harness::{BenchPlant, InputModel};
use crate::details::{self, LookupKind};
use crate::identity;
use crate::ledger::{Capability, DclProfile, Kam, DclRelease, DclReply, DclSti, LedgerMatch, Origin, Pin, Profile, Registry, Strategy, StrategyLedger};
use std::sync::Arc;
use crate::library;
pub use crate::addr::Addr;
pub use crate::image::BankLayout;
pub use crate::runtime::{wave_half_period, CalEdit, Inputs, Plant, MAX_OUTPUT_HISTORY};
use crate::runtime::{after_power, apply_inputs, generator_pins, harvest, sto_blocks, DclLink, OutputHistory, RunLimit, RunTotals, Runtime as State, StepHook, StoTrack};
use crate::program::Program;
use crate::phase::{self, PhaseProfile, PhaseReadout, PhaseTracker, StartPhase};
use crate::power::{self, KeyCommand, KeyPosition, ModulePower, PowerEdge, PowerEvent, Release};
use crate::routine::{self, routine_poll_states, LogKind, RoutineClock, RoutineHost, RoutineRun, RunStatus, ROUTINE_POLL_SLACK_S};
use crate::sto::StoBlock;
use crate::tables::{self, Definition, DefinitionMatch, TableCursor, Width};
use std::path::{Path, PathBuf};

mod inspect;
mod caledit;
pub use caledit::EditVersion;
mod save;
pub use save::{SaveCheck, SaveError};
mod debugging;
mod data;
pub use data::{ChecksumRule, ImageChecksum};
mod hex;
pub use hex::region_value;
mod value;
pub use value::*;
mod command;
pub use command::*;
mod dcl_link;
pub use dcl_link::*;
mod helpers;
pub use helpers::*;
mod scp_link;
pub use scp_link::*;
mod scan;
mod faults;
mod workbench;
mod authoring;
mod analysis;
pub use scan::*;

// ------------------------------------------------------------------------------ limits

/// Longest single `run`, emulated seconds (about 3 minutes of wall time in a release build).
pub const MAX_RUN_SECONDS: f64 = 3600.0;
pub const MAX_RUN_INSTRUCTIONS: u64 = 2_000_000_000;
/// Longest `read`, `write_ram` or `poke_cal`, bytes.
pub const MAX_BYTES: usize = 4096;
pub const MAX_DISASSEMBLE: u16 = 1000;
pub const MAX_TABLE_DIM: u16 = 64;
pub const MAX_SNAPSHOTS: usize = 64;
/// A routine stops after this much emulated time unless the command gives `max_seconds`.
pub const DEFAULT_ROUTINE_SECONDS: f64 = 1200.0;
/// The generic PIP pulses per crankshaft revolution, for an image whose ledger says nothing about
/// its engine ([`pips_per_rev_for`]): a V8's 4 (a 4-cylinder engine has 2, a V6 3). `set_pip_rpm`'s
/// `pips_per_rev` overrides it.
pub fn default_pips_per_rev() -> u8 {
    4
}

/// PIP pulses per crankshaft revolution for a PIP generator on an image with `ledger`, for every
/// front end: the engine profile's `pips_per_rev`; else half the ledger's `[features] cylinders`
/// when it is a single count of 4, 6 or 8 (one PIP per cylinder per engine cycle, what the ROM's
/// PIP count per cycle holds); else [`default_pips_per_rev`].
// Gate: CONSUMERS[engine] "session set_pip_rpm default" (cylinders / 2, else 4, without an engine profile).
pub fn pips_per_rev_for(ledger: Option<&StrategyLedger>) -> u8 {
    if let Some(e) = ledger.and_then(|l| l.profile.engine.as_ref()) {
        return e.pips_per_rev;
    }
    let cylinders = ledger.and_then(|l| l.description.feature("cylinders")).and_then(|f| f.v.as_deref()).and_then(|v| v.trim().parse::<u8>().ok());
    match cylinders {
        Some(c @ (4 | 6 | 8)) => c / 2,
        _ => default_pips_per_rev(),
    }
}
/// Highest square-wave frequency on an HSI pin, Hz (a PIP at 20,000 RPM with 16 pulses per
/// revolution is 5,333 Hz).
pub const MAX_WAVE_HZ: f64 = 10_000.0;
/// `outputs` returns this many of each unless asked for more.
pub const DEFAULT_OUTPUTS: usize = 100;
/// Commands kept in the command log; past this the log is marked truncated.
pub const MAX_LOG: usize = 100_000;
/// The value of a `key` command's `release` and `until`: back to On once the engine runs.
pub const RUNNING: &str = "running";
/// How long START with `release` or `until` waits for the engine to run unless `max_s` says,
/// emulated seconds (as a routine's `start`).
pub const DEFAULT_START_MAX_S: f64 = 10.0;

/// Half period, in machine states, of a PIP square wave for `rpm` with
/// [`default_pips_per_rev`] pulses per revolution (0 = off), at `sps` states per second.
pub fn pip_half_period(rpm: f64, sps: u64) -> u64 {
    if rpm < 1.0 {
        return 0;
    }
    wave_half_period(rpm / 60.0 * default_pips_per_rev() as f64, sps)
}

/// The loaded image, as given.
struct Image {
    /// The file name (the last component of the path).
    name: String,
    /// The path as the `load` gave it (relative paths are relative to the front end's base).
    path: String,
    bytes: Vec<u8>,
    /// The bank layout given at load (`None`: detected), kept for a reset; a `remap` replaces
    /// it with the new file order.
    layout: Option<BankLayout>,
    /// Supplied at load, never inferred from a strategy name or applied to the next image.
    rate_override: Option<u64>,
    /// The machine's mapping of `bytes`: the CPU kind, the bank map and where each bank's bytes
    /// are in the file (in file order).
    info: crate::image::ImageInfo,
    /// The boot bank's (or an 8061 image's) mapped range, inclusive.
    first: u16,
    last: u16,
    /// The image's identity, computed once at load (`identity::identify`).
    identity: identity::Identity,
    /// The code the identity walk reached (instruction starts), for lookup details.
    code: identity::CodeMap,
    /// How the session's ledgers relate to it on the definition side: `Registry::match_image`,
    /// or `Registry::related` when the verified ledger has no definition (a stub) or marks its
    /// definition as known wrong for the image's member (`definition_differs`).
    ledger_match: LedgerMatch,
    /// The definition side of that match.
    matched: DefinitionMatch,
    /// The definition verified for the image's strategy, if any.
    definition: Option<Definition>,
    /// The ledger verified for the image's strategy: its profile gates the strategy-specific
    /// features (see the module docs).
    ledger: Option<Arc<StrategyLedger>>,
    /// That ledger withholds its definition from this image (F14,
    /// [`StrategyLedger::withholds_definition`]): `has(Definition)` is false although the ledger
    /// declares it.
    definition_withheld: bool,
    /// Where that ledger (or EEC-V group) was found: beside the image's file, in the session's
    /// ledgers, or nowhere ([`library::locate`]).
    located: library::Located,
    /// The start-phase profile from that ledger, or why there is none (no ledger, no `phase`
    /// capability, or an entry that does not resolve). Built at load; a failure does not fail
    /// the load.
    phase_profile: Result<PhaseProfile, String>,
    /// The code descriptions its ledger's `[codes]` names (scan-tool plan §3.5): built at load; a
    /// family file that does not load is kept as the error, and the others still serve.
    codes: Arc<crate::codes::CodeBook>,
    codes_errors: Vec<crate::codes::CodeFileError>,
    /// The program database of the image as loaded (`crate::program`, analysis-workbench.md
    /// AN0), built on first use; calibration edits do not change it. 8061 and 8065 images.
    program: std::sync::OnceLock<Result<Arc<Program>, String>>,
    /// The bytes as last saved (`save_image`, constants-editor.md CE2) of every byte an edit had
    /// touched by then: there they are the net change's baseline. Empty until the first save.
    saved: std::collections::BTreeMap<(Option<u8>, u16), u8>,
    /// How many times the image has been saved this session (part of [`Session::edit_version`]).
    saves: u32,
    /// The sha256 of the file as it is on disk: as loaded, then as last saved.
    file_sha256: String,
}

impl Image {
    fn profile(&self) -> Option<&Profile> {
        self.ledger.as_ref().map(|l| &l.profile)
    }

    /// Whether the verified ledger declares `c` for this image: `definition` not where the
    /// ledger withholds it (F14).
    fn has(&self, c: Capability) -> bool {
        self.profile().is_some_and(|p| p.has(c)) && !(c == Capability::Definition && self.definition_withheld)
    }

    /// The page of the CART this machine's board carries: the DCL profile's, where the machine has
    /// it there ([`AttachError`] where it does not).
    // Gate: CONSUMERS[dcl] "session CART on the board".
    fn dcl_fit(&self, cpu: &Cpu) -> Result<u16, AttachError> {
        let Some(p) = self.has(Capability::Dcl).then(|| self.profile().and_then(|p| p.dcl.as_ref())).flatten() else { return Err(AttachError::NoDcl) };
        // The CART's page is the machine's: 0x0900 on an 8061, the companion window on an 8065.
        let want = if cpu.bus.x65.is_some() { 0x0F00 } else { 0x0900 };
        if p.page != want {
            return Err(AttachError::Page { profile: p.page, machine: want });
        }
        // On an 8065 the CART answers through the companion window, which a ledger's map may drop.
        let companion = cpu.bus.x65.as_deref().is_none_or(|x| x.windows().at(p.page).is_some_and(|w| w.kind == crate::bus65::WindowKind::Companion));
        if !companion {
            return Err(AttachError::NoCompanion(p.page));
        }
        Ok(p.page)
    }

    /// The DCL profile's self-test line at the level an open connector leaves it (its `sti`):
    /// command 25 stands in for the line, and the strategy reads a line at the model's power-on
    /// value as a request where it would start a self-test by itself. FACT (`resolved/verify.md`
    /// §1.1, §2): CBAZA reads A/D channel 11 below 559 counts as a request, and the model's
    /// power-on value is 512.
    // Gate: CONSUMERS[dcl] "session CART on the board".
    fn open_sti(&self, inputs: &mut Inputs) {
        let Some(p) = self.has(Capability::Dcl).then(|| self.profile().and_then(|p| p.dcl.as_ref())).flatten() else { return };
        match p.sti {
            Some((DclSti::Ad { channel, open, .. }, _)) => inputs.ad[channel as usize] = open,
            Some((DclSti::Hsi { pin, active_low }, _)) => inputs.hsi = if active_low { inputs.hsi | 1 << pin } else { inputs.hsi & !(1 << pin) },
            None => {}
        }
    }

    /// PIP pulses per revolution for `set_pip_rpm` ([`pips_per_rev_for`]).
    fn pips_per_rev(&self) -> u8 {
        pips_per_rev_for(self.ledger.as_deref())
    }

    /// The STO line (an LSO bit or an HSO channel), when the self-test profile gives it.
    fn sto_line(&self) -> Option<Pin> {
        self.profile().and_then(|p| p.self_test.as_ref()).map(|t| t.sto_line)
    }

    /// The file slot holding `bank` (`None` or 8: the plain space and the boot bank).
    fn slot(&self, bank: Option<u8>) -> Option<&crate::image::Slot> {
        let boot = Some(crate::image::BOOT_BANK);
        let plain = |b: Option<u8>| b.is_none() || b == boot;
        self.info.slots.iter().find(|s| s.bank == bank || (plain(s.bank) && plain(bank)))
    }

    /// Whether the image holds `len` bytes from `at`.
    fn contains(&self, at: Addr, len: usize) -> bool {
        self.slot(at.bank).is_some_and(|s| s.holds(at.addr, len))
    }

    /// The image's ranges, for refusals: `0x2000 to 0xFFFF` or `1:0x2000 to 1:0xFFFF, 8:...`.
    fn ranges(&self) -> String {
        let r = |s: &crate::image::Slot| match s.bank {
            Some(b) if self.info.slots.len() > 1 => format!("{b}:0x2000 to {b}:0x{:04X}", s.last()),
            _ => format!("0x2000 to 0x{:04X}", s.last()),
        };
        self.info.slots.iter().map(r).collect::<Vec<_>>().join(", ")
    }
}

/// What a `load` makes: the image as given and the machine built from it. They exist together
/// or not at all.
struct Loaded {
    image: Image,
    state: State,
}

/// Why a command on the image's memory (T1: `read`, `poke_cal`, `remap`, `fix_checksum`) is
/// refused. Its `Display` is the response's error text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionError {
    NoImage,
    /// A byte count outside 1-`max`: the `len` of a read, the `bytes` of an edit.
    Length { bytes: bool, max: usize },
    /// A read past 0xFFFF.
    PastEnd,
    /// A bank the image does not hold.
    NoBank(u8),
    /// An address outside the image's banks.
    NotInImage { what: &'static str, at: Addr, ranges: String },
    /// The image does not load, or remap, with that layout.
    Image(crate::image::LoadError),
    /// The command is for 8065 images.
    Not8065(&'static str),
    /// No checksum rule found in the image (an 8061's table, an 8065's sum loops).
    NoChecksumLoop,
    /// The word is not one the checksum sums.
    NotSummed(Addr),
    /// The strategy's ledger does not declare the capability the command needs.
    Lacks { what: &'static str, cap: Capability },
    /// The machine has no SCP bus controller.
    NoScp,
    /// A tester's request is refused.
    Scp(crate::scp::RequestError),
    /// `scp_request`'s `wait_s` is out of range.
    ScpWait,
    /// A fault is refused.
    Fault(crate::faults::FaultError),
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionError::NoImage => f.write_str(NO_IMAGE),
            SessionError::Length { bytes: false, max } => write!(f, "len must be 1-{max}"),
            SessionError::Length { bytes: true, max } => write!(f, "bytes must hold 1-{max} values"),
            SessionError::PastEnd => f.write_str("the read runs past 0xFFFF"),
            SessionError::NoBank(b) => write!(f, "the image has no bank {b}"),
            SessionError::NotInImage { what, at, ranges } => write!(f, "{what}: {at} is outside the image ({ranges}; RAM is changed with write_ram)"),
            SessionError::Image(e) => write!(f, "{e}"),
            SessionError::Not8065(what) => write!(f, "{what}: the code checksum it keeps is an 8065 (EEC-V) image's"),
            SessionError::NoChecksumLoop => f.write_str("fix_checksum: no checksum rule found in the image (an 8061's checksum table, an 8065's sum loops)"),
            SessionError::NotSummed(at) => write!(f, "fix_checksum: {at} is not an even word inside a range the checksum sums"),
            SessionError::Lacks { what, cap } => write!(f, "{what}: the strategy's ledger does not declare `{}`", cap.name()),
            SessionError::NoScp => f.write_str("No SCP bus controller on this machine (the strategy's ledger has no [machine.scp])"),
            SessionError::Scp(e) => write!(f, "scp_request: {e}"),
            SessionError::ScpWait => write!(f, "scp_request: wait_s must be more than 0 and at most {SCP_MAX_WAIT_S}"),
            SessionError::Fault(e) => write!(f, "fault_add: {e}"),
        }
    }
}

impl std::error::Error for SessionError {}

impl From<SessionError> for String {
    fn from(e: SessionError) -> String {
        e.to_string()
    }
}

impl From<crate::image::LoadError> for SessionError {
    fn from(e: crate::image::LoadError) -> SessionError {
        SessionError::Image(e)
    }
}

/// A machine, its plant and its history, driven by [`Command`]s.
#[derive(Default)]
pub struct Session {
    /// The image and its machine, from the first `load` that succeeds. `execute` refuses every
    /// other command before then ([`NO_IMAGE`]), so the commands reach it through
    /// [`Session::loaded`], [`Session::img`] and [`Session::st`].
    loaded: Option<Loaded>,
    snapshots: Vec<(String, State)>,
    /// State-changing commands since the load, as [`Command::to_value`] gives them. Not part of
    /// a snapshot: a restore is itself a logged command.
    log: Vec<Value>,
    log_truncated: bool,
    /// The strategy ledgers images are matched against; `None` is the built-in ones.
    registry: Option<Arc<Registry>>,
    /// The `ledgers` request that chose `registry` (a directory, or `dir: null` for none), logged
    /// ahead of every `load` so a replay loads the same ledgers. `None` only for a session that
    /// never chose: a plain [`Session::new`] or [`Session::with_registry`].
    ledgers_request: Option<Value>,
    /// The folder relative `load` paths resolve against when the session looks beside the image
    /// for its ledger; `None` is the current directory.
    base: Option<PathBuf>,
    /// The grid point a routine is being polled at ([`RoutineClock::due`]), machine states: the
    /// routine's clock ([`RoutineHost::now_s`]) while one runs. Every front end polls on the same
    /// grid, so the same routine gives the same log in the bench and in the UI.
    routine_now: Option<u64>,
    /// Loads, resets and key cycles so far: a front end re-bases its time anchors when it changes.
    restarts: u64,
    /// The key's transponder (EEC-V V4d): kept across loads, read when the PATS route is laid
    /// (load and reset; route (b)'s hold follows a change at once).
    transponder: crate::power::Transponder,
    /// The PATS route chosen in place of the ledger's (`set_pats_route`); a load drops it.
    pats_route: Option<crate::ledger::PatsRoute>,
    /// The scan tool: the link it is plugged into and its job ([`Session::scan_start`]); a load
    /// unplugs it.
    scan: scan::Scan,
    /// The engine and vehicle files the engine plant runs on in place of the ledger's links
    /// (`plant_files`, RUTH on BOB B3); a load drops them.
    plant_files: crate::engine::PlantFiles,
    /// Executions per code location since the load (the instruction at PC before each step), for
    /// `coverage` and the program database's counts: by address on an 8061, by (fetch bank,
    /// address) on an 8065 ([`crate::program::Loc`]). Not part of a snapshot: a restore does not
    /// take back what ran.
    executed: Vec<u32>,
    /// The `find_value` search's candidates (AN1); a load drops them.
    value_scan: Option<analysis::ValueScan>,
    /// Breakpoints, watchpoints, the stop events and the debug log (`crate::debug`): tool state,
    /// not machine state, so not part of a snapshot. The machine's tap (last writers) is in its
    /// bus. Every front end runs on this one ([`Session::advance_debug`]).
    debug: crate::debug::Debugger,
    /// Data reads per location since `track_reads` went on (`None`: off), indexed as the tap's
    /// locations ([`crate::debug::tap_key`]). Lent to the machine's tap for each run and taken
    /// back after it, so it is not machine state: a restore does not take back what was read.
    read_heat: Option<Box<[u32]>>,
    /// The strategy's notes (bookmarks), fresh at every load; a front end reads and writes their
    /// file ([`Session::notes_path`]).
    notes: crate::notes::Notes,
    /// The ledger draft being written (`draft_open` .. `draft_write`, analysis-workbench LW2):
    /// tool state over a ledger file, kept across loads.
    draft: Option<Box<crate::draft::Draft>>,
    /// The last probe, sweep or axis run since the load: its request and response, for
    /// `attach_evidence` with `measured`.
    last_measure: Option<(Value, Value)>,
}

/// A front end's hook with the session's execution count in front of it: every instruction the
/// one stepping loop runs is counted at its address before it runs (`coverage`).
struct Counting<'a, H: StepHook> {
    inner: &'a mut H,
    executed: &'a mut Vec<u32>,
}

impl<H: StepHook> StepHook for Counting<'_, H> {
    #[inline]
    fn before(&mut self, cpu: &Cpu, on: bool, n: u64) -> bool {
        self.inner.before(cpu, on, n)
    }
    #[inline]
    fn exec(&mut self, cpu: &Cpu) {
        let at = if cpu.bus.x65.is_some() { (cpu.fetch_bank() as usize) << 16 | cpu.pc as usize } else { cpu.pc as usize };
        if let Some(c) = self.executed.get_mut(at) {
            *c = c.saturating_add(1);
        }
        self.inner.exec(cpu);
    }
    #[inline]
    fn event(&mut self, cpu: &mut Cpu, event: &crate::cpu::Event, pc: u16) -> bool {
        self.inner.event(cpu, event, pc)
    }
    #[inline]
    fn powered_up(&mut self, cpu: &Cpu) {
        self.inner.powered_up(cpu);
    }
    #[inline]
    fn out_of_time(&mut self) -> bool {
        self.inner.out_of_time()
    }
}

const NO_IMAGE: &str = "no image loaded (send a load command first)";

fn check(ok: bool, msg: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(msg()) }
}

impl Session {
    pub fn new() -> Session {
        Session::default()
    }

    /// A session that matches images against `registry` (a plain session has no ledgers).
    pub fn with_registry(registry: Arc<Registry>) -> Session {
        Session { registry: Some(registry), ..Session::default() }
    }

    /// The folder a relative `load` path is relative to, for finding the ledger beside the
    /// image (eec-bench's script folder). Not logged: a replay gives its own.
    pub fn set_base(&mut self, base: &Path) {
        self.base = Some(base.to_path_buf());
    }

    /// The strategy ledgers images are matched against.
    pub fn registry(&self) -> Arc<Registry> {
        self.registry.clone().unwrap_or_else(Registry::empty)
    }

    /// The `ledgers` request: every `<dir>/*/ledger.toml` (`dir` relative to `base`), or no
    /// ledgers with `None`. Only before the first `load`;
    /// every later `load` logs it first (`dir: null` for none, so a replay that started with
    /// another folder drops it), so a replay loads the same set. Responds with the
    /// ledgers (the EEC-V groups are ledgers since EEC-V V3c; `groups` lists only old group files
    /// read beside ROMs), or every refusal.
    pub fn load_ledgers(&mut self, dir: Option<&str>, base: &Path) -> Response {
        check(self.loaded.is_none(), || "load ledgers before the image".into())?;
        let registry = match dir {
            None => Registry::empty(),
            Some(d) => Registry::load_dir(&base.join(d)).map_err(|rs| rs.iter().map(|r| r.to_string()).collect::<Vec<_>>().join("\n"))?,
        };
        self.registry = dir.map(|_| registry.clone());
        self.ledgers_request = Some(map([("cmd", "ledgers".into()), ("dir", dir.map_or(Value::Null, Value::from))]));
        let list = registry
            .ledgers
            .iter()
            .map(|l| map([("key", l.key.to_string().into()), ("strategy", l.strategy.clone().into()), ("source", l.source.clone().into()), ("origin", l.origin.name().into())]))
            .collect();
        let groups = registry.groups.iter().map(|g| map([("group", g.group.clone().into()), ("strategy", g.strategy.clone().into()), ("source", g.source.clone().into())])).collect();
        Ok(map([("ledgers", Value::List(list)), ("groups", Value::List(groups))]))
    }

    /// Matches images against `registry`, read from the library folder `dir`, and logs a
    /// `ledgers` request for `dir` ahead of every later `load` as [`Session::load_ledgers`] does,
    /// so a replay loads the same folder. eec-bench's default folder, which it reads tolerantly
    /// ([`Registry::scan_dirs`]) and answers no request for.
    pub fn use_library(&mut self, dir: &str, registry: Arc<Registry>) {
        self.registry = Some(registry);
        self.ledgers_request = Some(map([("cmd", "ledgers".into()), ("dir", dir.into())]));
    }

    /// Matches images against no ledgers, and logs a `ledgers` request with `dir: null` ahead of
    /// every later `load`, so a replay of the log also has none whatever folder the replaying
    /// session started with. eec-bench's `--no-ledgers`, an empty `EEC_LEDGERS_DIR`, or no
    /// default folder found.
    pub fn use_no_ledgers(&mut self) {
        self.registry = None;
        self.ledgers_request = Some(map([("cmd", "ledgers".into()), ("dir", Value::Null)]));
    }

    /// The `ledger` response (`docs/plans/ledger-format.md` §8): the verified ledger's key,
    /// strategy, names, source, how the image matched, the member image it is, its capabilities,
    /// conflicts and the whole file as a tree. With no verified ledger every field is null except
    /// `match` (and `related`, the key of a related ledger), and `capabilities` is empty.
    pub fn ledger_value(&self) -> Response {
        let img = self.image().ok_or(NO_IMAGE)?;
        let related = match &img.ledger_match {
            LedgerMatch::Related { ledger, .. } => Value::Str(ledger.key.to_string()),
            _ => Value::Null,
        };
        let Some(l) = img.ledger.as_ref() else {
            return Ok(map([
                ("key", Value::Null),
                ("strategy", Value::Null),
                ("short_name", Value::Null),
                ("source", Value::Null),
                ("origin", Value::Null),
                ("match", match_value(&img.matched)),
                ("related", related),
                ("member", Value::Null),
                ("capabilities", Value::List(Vec::new())),
                ("conflicts", Value::Null),
                ("file", Value::Null),
            ]));
        };
        let member = l.member_for(&img.bytes, &img.identity.calibration.to_string()).map(|m| m.id.clone());
        let summary = l.summary_value();
        let get = |k: &str| summary.get(k).cloned().unwrap_or(Value::Null);
        let mut out = vec![
            ("key".to_string(), get("key")),
            ("strategy".into(), get("strategy")),
            ("short_name".into(), get("short_name")),
            ("source".into(), get("source")),
            ("origin".into(), get("origin")),
        ];
        // An extends ledger only (§4.21): every other response keeps its keys.
        if let Some(x) = summary.get("extends") {
            out.push(("extends".into(), x.clone()));
        }
        out.extend([
            ("match".to_string(), match_value(&img.matched)),
            ("related".into(), related),
            ("member".into(), member.into()),
            ("capabilities".into(), get("capabilities")),
            ("conflicts".into(), get("conflicts")),
            ("file".into(), get("file")),
        ]);
        Ok(Value::Map(out))
    }

    /// The `ledger_write` response (ledger-format.md §14.12): writes a ledger beside the loaded
    /// image's file, the load path resolved against `base`, with [`library::write_ledger_for`]
    /// over the session's ledgers: an extends ledger when they know the image's strategy (or
    /// EEC-V group), else a base ledger (always, with `force_base`). Refused when the file is
    /// not there or no longer holds the loaded bytes, and when a ledger is already beside it.
    /// Not logged: it changes no session state.
    pub fn write_ledger(&self, force_base: bool, base: &Path) -> Response {
        let img = self.image().ok_or(NO_IMAGE)?;
        let rom = base.join(&img.path);
        let on_disk = std::fs::read(&rom).map_err(|e| format!("ledger_write needs the loaded image's file: {}: {e}", rom.display()))?;
        check(on_disk == img.bytes, || format!("ledger_write: {} no longer holds the loaded image", rom.display()))?;
        let w = library::write_ledger_for(&rom, &img.bytes, &library::RegistryLibrary(self.registry()), force_base)?;
        Ok(map([("path", w.path.display().to_string().into()), ("form", w.form.name().into()), ("origin", Origin::Written.name().into())]))
    }

    /// The `strategies` response (ledger-format.md §14.9): every strategy of the session's
    /// registry, ledgers then EEC-V groups, with the fields a strategy list shows. Needs no image.
    pub fn strategies_value(&self) -> Response {
        Ok(map([("strategies", Value::List(self.registry().strategies().map(|s| s.list_value()).collect()))]))
    }

    /// The `strategy` response (§14.9): one strategy of the session's registry, by strategy key
    /// or EEC-V group id, with its members, vehicles, features and catalogue entry. Needs no image.
    pub fn strategy_value(&self, key: &str) -> Response {
        match self.registry().strategy(key) {
            Some(s) => Ok(s.as_ref().detail_value()),
            None => Err(format!("no strategy {key} in the session's ledgers")),
        }
    }

    /// The verified ledger's profile when it declares `c`; otherwise the refusal (§6.4) for
    /// `what`, ending with `hint`.
    /// It returns the ledger (shared), whose `profile` the caller reads.
    fn need(&self, c: Capability, what: &str, hint: &str) -> Result<Arc<StrategyLedger>, String> {
        self.need_of(self.img(), c, what, hint)
    }

    /// [`Session::need`] for `img`, which `load` asks of before the session holds it.
    fn need_of(&self, img: &Image, c: Capability, what: &str, hint: &str) -> Result<Arc<StrategyLedger>, String> {
        match &img.ledger {
            Some(l) if l.profile.has(c) => Ok(l.clone()),
            _ => Err(self.registry().refusal(c, what, &img.matched.describe(), hint)),
        }
    }

    /// Runs one command. A state-changing command that succeeds is added to the command log
    /// (a `load` starts a new log).
    pub fn execute(&mut self, cmd: Command) -> Response {
        let logged = cmd.changes_state().then(|| cmd.to_value());
        let measure = matches!(cmd, Command::Probe { .. } | Command::Sweep { .. } | Command::Axis { .. }).then(|| cmd.to_value());
        let is_load = matches!(cmd, Command::Load { .. } | Command::LoadAtRate { .. });
        let rebuilds = is_load || matches!(cmd, Command::Reset | Command::KeyCycle | Command::KamRestore { .. } | Command::Restore { .. });
        let r = self.dispatch(cmd);
        if rebuilds && r.is_ok() {
            self.debug.machine_changed();
        }
        if is_load && r.is_ok() {
            self.last_measure = None;
        }
        if let (Ok(v), Some(req)) = (&r, measure) {
            self.last_measure = Some((req, v.clone()));
        }
        if let (Ok(_), Some(v)) = (&r, logged) {
            if is_load {
                self.log.clear();
                self.log_truncated = false;
                self.log.extend(self.ledgers_request.clone());
            }
            if self.log.len() < MAX_LOG {
                self.log.push(v);
            } else {
                self.log_truncated = true;
            }
            // An 8065 load names its expander model, so a replay runs on the same one.
            if let Some(m) = self.cpu().and_then(|c| c.bus.x65.as_deref()).map(|x| x.lsi_model()).filter(|_| is_load) {
                self.log.push(Command::SetLsi { model: m }.to_value());
            }
            // And its key's transponder where it matters (a strategy with a PATS profile, or a
            // key that is not valid), so a replay lays the same route whatever the replaying
            // session's key (before any instruction runs, a lifted route leaves the machine as a
            // load with that key would).
            let pats = self.loaded.as_ref().and_then(|l| l.image.ledger.as_ref()).is_some_and(|l| l.profile.has(Capability::Pats));
            if is_load && (pats || self.transponder != crate::power::Transponder::Valid) {
                self.log.push(Command::SetTransponder { transponder: self.transponder }.to_value());
            }
        }
        r
    }

    fn dispatch(&mut self, cmd: Command) -> Response {
        match cmd {
            Command::Load { path, image, layout } => return self.load(path, image, layout, None),
            Command::LoadAtRate { path, image, layout, states_per_second } => return self.load(path, image, layout, Some(states_per_second)),
            _ => {}
        }
        // The draft works on a ledger file, with or without an image.
        if let Some(r) = self.draft_command(&cmd) {
            return r;
        }
        // The key's transponder is the host's, not the image's: it may be set before a load.
        if let (Command::SetTransponder { transponder }, None) = (&cmd, &self.loaded) {
            return self.set_transponder(*transponder);
        }
        if self.loaded.is_none() {
            return Err(NO_IMAGE.into());
        }
        match cmd {
            Command::Load { .. } | Command::LoadAtRate { .. } => unreachable!("handled above"),
            Command::Info => Ok(self.info()),
            Command::Reset => self.reset(),
            Command::KeyCycle => self.key_cycle().map(|()| map([("time_s", self.now_s().into())])),
            Command::KamRead => self.kam_read(),
            Command::KamRestore { bytes } => self.kam_restore(bytes),
            Command::Key { position, hold_s, hold, release, until, max_s } => self.key_cmd(position, hold_s, hold, release, until, max_s),
            Command::Phase { history } => self.phase_cmd(history),
            Command::Run(len) => self.run(len),
            Command::SetAd { channel, counts } => self.set_ad(channel, counts),
            Command::SetExt { channel, counts } => self.set_ext(channel, counts),
            Command::SetHsi { pins } => self.set_hsi(pins),
            Command::SetLsi { model } => self.set_lsi(model),
            Command::StopHlosWrites { on } => self.stop_hlos_writes(on).map_err(String::from),
            Command::SetTransponder { transponder } => self.set_transponder(transponder),
            Command::SetPatsRoute { route } => self.set_pats_route(route),
            Command::ScpRequest { request, wait_s } => self.scp_request(&request, wait_s).map_err(String::from),
            Command::ScpFrames { last } => self.scp_frames(last).map_err(String::from),
            Command::ScanLinks => Ok(self.scan_links_value()),
            Command::ScanState => Ok(self.scan_state_value()),
            Command::Scan { request, max_s } => self.scan_cmd(request, max_s),
            Command::SetPipRpm { rpm, pips_per_rev } => self.set_pip_rpm(rpm, pips_per_rev),
            Command::SetHsiWave { pin, hz } => self.set_hsi_wave(pin, hz),
            Command::SetHsiPulse { pin, high_states, low_states } => self.set_hsi_pulse(pin, high_states, low_states),
            Command::Inputs => Ok(self.inputs()),
            Command::Outputs { last } => self.outputs(last),
            Command::Plant(kind) => self.set_plant(kind),
            Command::PlantFiles { engine, vehicle } => self.set_plant_files(engine, vehicle),
            Command::ChargePlant { profile } => {
                let model = match profile {
                    None => None,
                    Some(text) => {
                        check(self.st().edits.is_empty(), || "charge_plant: load the image without session edits".into())?;
                        let p = crate::charge::ChargeProfile::parse(&text)
                            .and_then(|p| p.bind(&self.st().cpu, &self.img().identity))
                            .map_err(|e| e.to_string())?;
                        Some(Box::new(p))
                    }
                };
                let st = self.st_mut();
                if st.feedback_pins() != 0 {
                    st.release_feedback();
                    apply_inputs(st);
                }
                st.charge = model;
                Ok(self.charge_status())
            }
            Command::ChargeEngine { engine, cell } => {
                check(self.st().edits.is_empty(), || "charge_engine: load the image without session edits".into())?;
                self.st_mut().charge.as_mut().ok_or("charge_engine: attach charge_plant first")?
                    .set_engine(&engine, &cell).map_err(|e| e.to_string())?;
                Ok(self.charge_status())
            }
            Command::ChargeFeedback { crank, sync } => {
                let st = self.st_mut();
                check(st.edits.is_empty() && st.power.module_on() && st.plant.kind() == PlantKind::None,
                    || "charge_feedback: use a powered unedited image with plant none".into())?;
                st.charge.as_mut().ok_or("charge_feedback: attach a charge engine with shaft first")?
                    .arm(&st.cpu, crank, sync).map_err(|e| e.to_string())?;
                Ok(self.charge_status())
            }
            Command::Charge => Ok(self.charge_status()),
            Command::ChargeSectors => Ok(self.charge_sectors()),
            Command::Engine(s) => self.engine_cmd(s),
            Command::Read { addr, len } => self.read(addr, len).map_err(String::from),
            Command::Remap { order } => self.patches_lifted(|s| s.remap(order)).map_err(String::from),
            Command::FixChecksum { at } => self.patches_lifted(|s| s.fix_checksum(at)).map_err(String::from),
            Command::SaveImage { path, fix_checksum } => self.patches_lifted(|s| s.save_image(path, fix_checksum)).map_err(String::from),
            Command::ReadWord { addr } => {
                let w = self.st().cpu.bus.peek16(addr);
                Ok(map([("addr", hex(addr)), ("value", w.into()), ("signed", (w as i16).into())]))
            }
            Command::WriteRam { addr, bytes } => self.write_ram(addr, bytes),
            Command::PokeCal { addr, bytes } => self.patches_lifted(|s| s.poke_cal(addr, bytes)).map_err(String::from),
            Command::SetCal { edits } => self.patches_lifted(|s| s.set_cal(edits)).map_err(String::from),
            Command::RevertCal { targets } => self.patches_lifted(|s| s.revert_cal(targets)).map_err(String::from),
            Command::Edits => Ok(self.edits()),
            Command::UndoEdits { last } => self.patches_lifted(|s| s.undo_edits(last)),
            Command::Snapshot { name } => self.snapshot(name),
            Command::Restore { name } => self.restore(&name),
            Command::DropSnapshot { name } => self.drop_snapshot(&name),
            Command::Snapshots => Ok(self.snapshot_list()),
            Command::Diff { a, b } => self.diff(&a, b.as_deref()),
            Command::Lookups => Ok(self.lookups()),
            Command::LookupDetails { addr, kind } => self.lookup_details(addr, kind).map(|d| d.value()),
            Command::Undefined { details } => Ok(self.undefined(details)),
            Command::Definition => Ok(self.definition()),
            Command::TableCells { addr, rows, cols, signed } => self.table_cells(addr, rows, cols, signed),
            Command::FunctionPoints { addr, word, x_signed, y_signed } => Ok(self.function_points(addr, word, x_signed, y_signed)),
            Command::Disassemble { addr, count } => self.disassemble(addr, count),
            Command::Operands { addr } => self.instruction_operands(addr),
            Command::Program => self.program().map(|p| p.summary_value()),
            Command::Functions => self.program().map(|p| p.functions_value(&self.executed)),
            Command::Function { addr } => self.program().and_then(|p| p.function_value(p.loc(addr)?, &self.executed)),
            Command::Xrefs { addr, len } => self.program().and_then(|p| Ok(p.xrefs_value(p.loc(addr)?, len))),
            Command::RamVars => self.program().map(|p| p.ram_value()),
            Command::CalReads => self.program().map(|p| p.cal_value()),
            Command::Coverage { details } => self.program().map(|p| p.coverage_value(&self.executed, details)),
            Command::Break { addr, condition, log, temporary, ignore } => self.set_break(addr, condition, log, temporary, ignore),
            Command::Unbreak { addr } => self.unbreak(addr),
            Command::Watch { addr, len, on, condition } => self.set_watch(addr, len, on, condition),
            Command::Unwatch { addr } => self.unwatch(addr),
            Command::BreakOn { illegal, watchdog, interrupts } => self.break_on(illegal, watchdog, interrupts),
            Command::Breakpoints => Ok(self.breakpoints_value()),
            Command::Step { count } => self.step(count),
            Command::StepOver { max_seconds } => self.step_over(max_seconds),
            Command::StepOut { max_seconds } => self.step_out(max_seconds),
            Command::RunTo { addr, max_seconds } => self.run_to(addr, max_seconds),
            Command::Stack => self.stack(),
            Command::Eval { expr } => self.eval(&expr),
            Command::LastWriter { addr, len } => self.last_writer(addr, len),
            Command::DebugLog { last } => Ok(self.debug_log(last)),
            Command::TrackWrites { on } => self.track_writes(on),
            Command::TrackReads { on } => self.track_reads(on),
            Command::Regions { lo, hi } => self.regions_cmd(lo, hi),
            Command::Inspect { addr } => self.inspect(addr),
            Command::Bookmark { id, name, addr, len, comment, color, this_calibration } => self.bookmark(id, name, addr, len, comment, color, this_calibration),
            Command::Unbookmark { id } => self.unbookmark(&id),
            Command::Bookmarks => self.bookmarks(),
            Command::Notes { text } => self.notes_cmd(text),
            Command::ReadHeat { lo, hi, undefined, limit } => self.read_heat_cmd(lo, hi, undefined, limit),
            Command::Census { wiring, conditions, plant, heat } => {
                let (v, h) = self.census(wiring, &conditions, plant, heat)?;
                if let Some(h) = h {
                    self.add_heat(&h);
                }
                Ok(v)
            }
            Command::Probe { change, watch, seconds } => self.probe(change, &watch, seconds),
            Command::Sweep { channel, from, to, steps, watch, seconds } => self.sweep(channel, from, to, steps, &watch, seconds),
            Command::Axis { addr } => self.axis(addr),
            Command::DefineLookup { addr, kind, id } => self.define_lookup(addr, kind, id),
            Command::AttachEvidence { entry, kind, src, label, result, field, measured } => self.attach_evidence(&entry, kind, src, label, result, field, measured),
            Command::DraftOpen { .. }
            | Command::Draft { .. }
            | Command::Define { .. }
            | Command::SetLabel { .. }
            | Command::DropEntry { .. }
            | Command::DraftDiff
            | Command::DraftWrite { .. }
            | Command::DraftDiscard => unreachable!("draft commands are handled before the image check"),
            Command::DataInfo { lo, hi, window } => self.data_info(lo, hi, window),
            Command::Find { what, lo, hi, limit } => self.find(&what, lo, hi, limit),
            Command::Checksum { lo, hi } => self.checksum(lo, hi),
            Command::Slice { addr, len } => self.slice_cmd(addr, len),
            Command::FindValue { op, width, signed } => self.find_value(op, width, signed),
            Command::CallGraph { addr, depth } => self.callgraph(addr, depth),
            Command::Readings => self.readings_value(),
            Command::Codes => self.codes_cmd(),
            Command::StoredCodes => self.stored_codes_cmd().map_err(String::from),
            Command::FaultAdd { spec } => self.fault_add(&spec).map_err(String::from),
            Command::FaultClear { which } => Ok(self.fault_clear(&which)),
            Command::Faults => Ok(self.faults_value()),
            Command::FaultTargets => Ok(self.fault_targets()),
            Command::Routine { source, max_seconds } => self.routine(source, max_seconds),
            Command::Log => Ok(self.log_value()),
            Command::DclAttach => self.dcl_attach(),
            Command::DclDetach => self.dcl_detach(),
            Command::DclHandshake => self.dcl_handshake(),
            Command::DclSend(m) => self.dcl_send(m),
            Command::DclCommand { code, nibble, param } => self.dcl_command(code, nibble, param),
            Command::DclBaud { baud } => self.dcl_baud(baud),
            Command::DclPids { rows } => self.dcl_pids(rows),
            Command::DclFaults => self.dcl_faults(),
            Command::DclKoeo { max_blocks, numberless } => self.dcl_koeo(max_blocks, numberless),
            Command::DclFrames { last } => self.dcl_frames(last),
        }
    }

    /// The command log (see [`Command::Log`]).
    pub fn log(&self) -> &[Value] {
        &self.log
    }

    fn log_value(&self) -> Value {
        map([("count", self.log.len().into()), ("truncated", self.log_truncated.into()), ("commands", Value::List(self.log.clone()))])
    }

    /// The image and its machine, for a command: `execute` has refused it without them.
    fn loaded(&self) -> &Loaded {
        self.loaded.as_ref().expect("checked by execute")
    }

    fn loaded_mut(&mut self) -> &mut Loaded {
        self.loaded.as_mut().expect("checked by execute")
    }

    fn st(&self) -> &State {
        &self.loaded().state
    }

    fn st_mut(&mut self) -> &mut State {
        &mut self.loaded_mut().state
    }

    fn img(&self) -> &Image {
        &self.loaded().image
    }

    /// The loaded image, if there is one (for what may be asked before a `load`).
    fn image(&self) -> Option<&Image> {
        self.loaded.as_ref().map(|l| &l.image)
    }

    /// The machine and its history, if an image is loaded.
    fn state(&self) -> Option<&State> {
        self.loaded.as_ref().map(|l| &l.state)
    }

    /// Executions per code location since the load ([`crate::program::Loc`]: by address on an
    /// 8061, by (fetch bank, address) on an 8065); empty before a load. Front ends draw coverage
    /// from it (the disassembly's strip, the Program window).
    pub fn executed(&self) -> &[u32] {
        &self.executed
    }

    /// The machine, for front ends and tests that need more than the commands give.
    pub fn cpu(&self) -> Option<&Cpu> {
        self.state().map(|s| &s.cpu)
    }

    /// The table cursor: every lookup the strategy made since the last load, reset or key cycle.
    pub fn cursor(&self) -> Option<&TableCursor> {
        self.state().map(|s| &s.cursor)
    }

    /// The same, to change what no command reaches (a front end's memory editor, a test's poke).
    pub fn cpu_mut(&mut self) -> Option<&mut Cpu> {
        self.loaded.as_mut().map(|l| &mut l.state.cpu)
    }

    /// The runtime every front end shares ([`Runtime`](crate::runtime::Runtime)): the machine,
    /// its plant, inputs, outputs, STO record, power and phase history.
    pub fn runtime(&self) -> Option<&State> {
        self.state()
    }

    /// The same, for a front end that sets its inputs there and re-applies them
    /// ([`crate::runtime::apply_inputs`]).
    pub fn runtime_mut(&mut self) -> Option<&mut State> {
        self.loaded.as_mut().map(|l| &mut l.state)
    }

    /// The loaded image's identity (one walk of its code at load).
    pub fn identity(&self) -> Option<&identity::Identity> {
        self.image().map(|i| &i.identity)
    }

    /// The code the identity walk reached, for lookup details.
    pub fn code_map(&self) -> Option<&identity::CodeMap> {
        self.image().map(|i| &i.code)
    }

    /// The start-phase profile, where the ledger declares one that resolves.
    pub fn phase_profile(&self) -> Option<&PhaseProfile> {
        self.image().and_then(|i| i.phase_profile.as_ref().ok())
    }

    /// Loads, resets and key cycles so far (a routine's key cycle among them).
    pub fn restarts(&self) -> u64 {
        self.restarts
    }

    /// Matches later loads against `registry` (a front end's library), without logging a
    /// `ledgers` request.
    pub fn set_registry(&mut self, registry: Arc<Registry>) {
        self.registry = Some(registry);
    }

    /// The STO blocks decoded so far, as `codes` reports them; none without a self-test profile.
    pub fn codes(&mut self) -> Vec<StoBlock> {
        self.sto_blocks()
    }

    /// The engine simulator, while it is the plant.
    pub fn engine(&self) -> Option<&EngineSim> {
        match &self.state()?.plant {
            Plant::Engine(e) => Some(e),
            _ => None,
        }
    }

    /// The image as loaded with the current edits applied, in the loaded file's layout. With no
    /// edits it is byte-identical to the file.
    pub fn current_image(&self) -> Option<Vec<u8>> {
        let Loaded { image: img, state: st } = self.loaded.as_ref()?;
        let bus = &st.cpu.bus;
        // Each bank back to its own slot, in the file's (or the remap's) order.
        // A PATS route's host patches are not the image's: the bytes under them go out.
        Some(crate::image::export(&img.info, &img.bytes, |bank, a| {
            let at = Addr { bank: bank.filter(|&b| b != crate::image::BOOT_BANK), addr: a };
            st.host_patches.iter().find(|p| p.at == at).map_or_else(|| bus.rom_at(at), |p| p.old)
        }))
    }

    /// Emulated seconds since the machine was built (load or reset).
    pub fn now_s(&self) -> f64 {
        self.state().map_or(0.0, |s| s.cpu.bus.periph.states as f64 / s.cpu.states_per_second() as f64)
    }

    // -------------------------------------------------------------------------- load, reset

    fn load(&mut self, path: String, bytes: Vec<u8>, layout: Option<BankLayout>, rate: Option<u64>) -> Response {
        // The ledger beside the image's file, else the session's ledger of its key (or EEC-V
        // group): ledger-format.md §5.1.
        let registry = self.registry();
        let file = self.base.as_deref().map_or_else(|| PathBuf::from(&path), |b| b.join(&path));
        self.load_found_at_rate(path, bytes, layout, rate, |bytes, id| {
            let located = library::locate_probe(Some(&file), &library::Probe::with_identity(bytes, id), &library::RegistryLibrary(registry.clone()));
            let strategy = located.strategy();
            (located, strategy)
        })
    }

    /// Loads an image whose strategy `find` locates from its bytes and identity: the session's
    /// own lookup ([`Session::load`]), or a front end's (the UI's, which also looks in its user
    /// index and may write a ledger beside the ROM). `find` returns what the lookup found and the
    /// strategy to use (a ledger held in memory where the lookup's folder cannot be written).
    pub fn load_found(&mut self, path: String, bytes: Vec<u8>, layout: Option<BankLayout>, find: impl FnOnce(&[u8], &identity::Identity) -> (library::Located, Option<Strategy>)) -> Response {
        self.load_found_at_rate(path, bytes, layout, None, find)
    }

    fn load_found_at_rate(&mut self, path: String, bytes: Vec<u8>, layout: Option<BankLayout>, rate_override: Option<u64>, find: impl FnOnce(&[u8], &identity::Identity) -> (library::Located, Option<Strategy>)) -> Response {
        if let Some(rate) = rate_override {
            use crate::ledger::MachineProfile;
            let bounds = MachineProfile::MIN_RATE..=MachineProfile::MAX_RATE;
            check(bounds.contains(&rate), || format!("states_per_second must be in {bounds:?}, not {rate}"))?;
        }
        let name = path.rsplit(['/', '\\']).next().filter(|n| !n.is_empty()).unwrap_or(&path).to_string();
        check(!bytes.is_empty(), || "the image is empty".into())?;
        // A dump whose bank order detection cannot find loads with the order a ledger's member
        // gives its file (by sha256); the strategy found for it must then be that ledger.
        let mut supplier = None;
        let mut layout = layout;
        let cpu = match crate::machine_with_layout(&bytes, layout.as_ref()) {
            Ok(cpu) => cpu,
            Err(e) if layout.is_none() && matches!(crate::image::classify(&bytes), Err(crate::image::LoadError::NeedsBankMap { .. })) => {
                let registry = self.registry();
                let file = self.base.as_deref().map_or_else(|| PathBuf::from(&path), |b| b.join(&path));
                let (l, lay) = library::layout_for(Some(&file), &crate::sha256::hex(&bytes), &library::RegistryLibrary(registry.clone()), &registry).ok_or_else(|| format!("cannot load {name}: {e}"))?;
                let cpu = crate::machine_with_layout(&bytes, Some(&lay)).map_err(|e| format!("cannot load {name}: {e}"))?;
                supplier = Some(l);
                layout = Some(lay);
                cpu
            }
            Err(e) => return Err(format!("cannot load {name}: {e}")),
        };
        // Bus::load_rom's mapping (`ImageInfo::slots`): a 64K file maps whole (its first 8K is
        // under RAM and is not used); anything up to 56K maps at 0x2000; a 56K file with a short
        // trailer maps its first 56K; a multi-bank 8065 file holds each bank's 0x2000 upwards in
        // its own slot, and the session reads, edits and exports every bank there.
        let info = cpu.bus.image.clone().expect("a loaded bus records its image");
        let plain = info.slots.iter().find(|s| s.bank.is_none_or(|b| b == crate::image::BOOT_BANK)).copied();
        let len = plain.map_or(0, |s| s.len);
        // Identity once per load: one walk of the code (about 0.2 s), shared by the identity and
        // the definition match.
        let map = identity::code_map(&cpu.bus);
        let id = identity::identify_with(&cpu.bus, &map);
        let registry = self.registry();
        let (located, strategy) = find(&bytes, &id);
        let ledger = match strategy {
            Some(Strategy::Ledger(l)) => Some(l),
            _ => None,
        };
        if let Some(s) = &supplier {
            check(ledger.as_ref().is_some_and(|l| l.key == s.key), || format!("cannot load {name}: its bank order is {}'s, but its code is not that strategy's", s.short_name))?;
        }
        // A verified ledger with no definition (a stub: identity and vehicle data only) leaves the
        // definition side as it is without it: related to the nearest other ledger, or none
        // (ledger-format.md §14.7). So does an image whose ledger withholds the definition from
        // it (`definition_differs`, §4.2, §5.2, F14): it is served no definition, and `info`'s
        // capabilities leave `definition` out (`Image::has`).
        let withheld = ledger.as_ref().is_some_and(|l| l.withholds_definition(&bytes, &id.calibration.to_string()));
        let ledger_match = match &ledger {
            Some(l) if l.definition.is_some() && !withheld => LedgerMatch::Verified(l.clone()),
            _ => registry.related(&cpu.bus, &map, &id),
        };
        let matched = DefinitionMatch::from_ledger_match(&ledger_match);
        let definition = matched.clone().verified();
        let mut cpu = cpu;
        // The strategy's machine: its crystal and an 8065's odd word-direct rule (D6).
        if let Some(l) = &ledger {
            l.machine.apply(&mut cpu);
        }
        // Before any time-based input, plant or power-on setup. Keep the ledger immutable.
        if let Some(rate) = rate_override {
            cpu.bus.periph.states_per_second = rate;
        }
        let phase_profile = ledger.as_deref().ok_or_else(|| "no strategy ledger".to_string()).and_then(PhaseProfile::from_ledger);
        let cursor = TableCursor::for_image(&cpu.bus);
        let file_sha256 = crate::sha256::hex(&bytes);
        let image = Image {
            name,
            path,
            bytes,
            layout,
            rate_override,
            info,
            first: 0x2000,
            last: (0x2000 + len.max(1) - 1) as u16,
            identity: id,
            code: map,
            ledger_match,
            matched,
            definition,
            ledger,
            definition_withheld: withheld,
            located,
            phase_profile,
            codes: Arc::default(),
            codes_errors: Vec::new(),
            program: std::sync::OnceLock::new(),
            saved: std::collections::BTreeMap::new(),
            saves: 0,
            file_sha256,
        };
        let mut image = image;
        if let Some(l) = image.ledger.clone() {
            let cwd = std::env::current_dir().unwrap_or_default();
            let near = [std::path::Path::new(&l.source), cwd.as_path()];
            let families_inferred = l.codes.families_label == Some(crate::defs::Label::Inference);
            let mut book = crate::codes::CodeBook { own: l.codes.own.iter().cloned().collect(), families: Vec::new(), families_inferred };
            for f in &l.codes.families {
                match crate::codes::CodeFamily::for_name(f, &near) {
                    Ok(fam) => book.families.push(Arc::new(fam)),
                    Err(e) => image.codes_errors.push(e),
                }
            }
            image.codes = Arc::new(book);
        }
        // A DCL strategy's board has its CART fitted from power-on, and its self-test line at the
        // level an open connector leaves it (scan-tool plan SC2a): a tool only plugs in.
        if let Ok(page) = image.dcl_fit(&cpu) {
            cpu.bus.attach_cart(page);
        }
        let outputs = OutputHistory::after_power(cpu.bus.periph.hso_fired);
        let mut inputs = Inputs { pips_per_rev: image.pips_per_rev(), ..Inputs::default() };
        image.open_sti(&mut inputs);
        // The key On, powered. With a Keep-Alive Memory range the key can power the module off;
        // without one it never powers off (nothing says which RAM would survive).
        let power = ModulePower::new(self.kam_of(&image).ok());
        let mut st = State { cpu, plant: Plant::None, charge: None, cursor, inputs, sto: StoTrack::default(), outputs, edits: Vec::new(), link: None, power, phase: PhaseTracker::default(), power_ons: 0, host_patches: Vec::new(), pats_hold: Vec::new(), scp_reader: None, faults: Default::default(), clock_base: 0 };
        after_power(&mut st);
        // The image and its machine replace the old ones together.
        let banked = st.cpu.kind() != crate::cpu::CpuKind::I8061;
        self.loaded = Some(Loaded { image, state: st });
        self.executed = vec![0; if banked { 0x10_0000 } else { 0x10000 }];
        if self.read_heat.is_some() {
            self.read_heat = Some(debugging::heat_counts(banked));
        }
        self.reset_notes();
        self.pats_route = None;
        self.scan = scan::Scan::default();
        self.value_scan = None;
        self.plant_files = crate::engine::PlantFiles::default();
        self.lay_pats_route();
        self.snapshots.clear();
        self.restarts += 1;
        Ok(self.info())
    }

    fn reset(&mut self) -> Response {
        let mut cpu = crate::machine_with_layout(&self.img().bytes, self.img().layout.as_ref())?;
        // The new machine's RAM is a first power-up's, as at load (`[machine] power_on_ram`).
        if let Some(l) = &self.img().ledger {
            l.machine.fill_power_on_ram(&mut cpu);
        }
        let cart_page = self.img().dcl_fit(&cpu).ok();
        let st = &mut self.loaded.as_mut().ok_or(NO_IMAGE)?.state;
        // A reset rebuilds the machine, not its crystal.
        cpu.bus.periph.states_per_second = st.cpu.states_per_second();
        // An 8065's host settings outlive the reset: its odd word-direct rule, its window map and
        // its expander model.
        if let (Some(x), Some(old)) = (cpu.bus.x65.as_deref_mut(), st.cpu.bus.x65.as_deref()) {
            x.word_direct_a0 = old.word_direct_a0;
            x.set_windows(old.windows().clone());
            if x.lsi_model() != old.lsi_model() {
                x.set_lsi_model(old.lsi_model());
            }
            x.hlos.writes_stopped = old.hlos.writes_stopped;
            // The bus controller and the nodes on its bus are the machine's too.
            x.scp = old.scp.as_deref().map(|c| Box::new(c.rebuilt()));
            // So are its device select registers and its frequency captures (rebuilt with no
            // edges, as at load).
            x.device_select = old.device_select.clone();
            x.captures = old.captures.iter().map(|c| crate::bus65::Capture::new(c.spec)).collect();
            // And the devices behind its expander, empty as at load.
            x.expander = crate::bus65::ExpanderDevices::new(old.expander.spec.clone());
        }
        for e in &st.edits {
            write_rom(&mut cpu, e.addr, &e.new);
        }
        if let Plant::Engine(e) = &mut st.plant {
            e.key_off(&mut cpu);
        }
        // The CART is on the board: a new machine has it as the old one did.
        if let Some(page) = cart_page {
            cpu.bus.attach_cart(page);
        }
        // The new machine has none of the old one's host patches (the route lays them again).
        st.host_patches.clear();
        // Its states start again; the session's clock does not, and the wiring's faults are
        // the new machine's too.
        st.clock_base += st.cpu.bus.periph.states;
        st.cpu = cpu;
        crate::runtime::install_faults(st);
        // The key stays where it is (a RESET-pin reset does not turn it): with it Off or Acc the
        // new machine stays unpowered. The machine's states restart, so a START hold and the run
        // anchor go, and the power and phase histories start again (build plan D21).
        st.power.rebuilt();
        st.phase = PhaseTracker::default();
        st.plant.set_supply(st.power.supply());
        after_power(st);
        self.lay_pats_route();
        self.restarts += 1;
        Ok(map([("time_s", self.now_s().into()), ("edits_applied", self.st().edits.len().into())]))
    }

    /// The Keep-Alive Memory range, where the key-cycle profile gives it.
    fn kam(&self) -> Result<Kam, String> {
        self.kam_of(self.img())
    }

    /// [`Session::kam`] for `img`, which `load` asks of before the session holds it.
    fn kam_of(&self, img: &Image) -> Result<Kam, String> {
        // Gate: CONSUMERS[key_cycle] "session key_cycle".
        let l = self.need_of(img, Capability::KeyCycle, "key_cycle", "; use reset")?;
        Ok(l.profile.key_cycle.as_ref().expect("declared").kam.clone())
    }

    /// PIP pulses per revolution for `set_pip_rpm`: the loaded image's ([`Image::pips_per_rev`]).
    fn pips_per_rev_default(&self) -> u8 {
        self.image().map_or_else(default_pips_per_rev, Image::pips_per_rev)
    }

    /// The STO line (an LSO bit or an HSO channel), when the self-test profile gives it.
    fn sto_line(&self) -> Option<Pin> {
        self.image().and_then(Image::sto_line)
    }

    /// The legacy zero-time key cycle; refused while the key is Off or Acc (build plan D21),
    /// before anything changes.
    fn key_cycle(&mut self) -> Result<(), String> {
        let kam = self.kam()?;
        let st = self.st_mut();
        check(st.power.key().vpwr(), || "Ignition off".into())?;
        if let Plant::Engine(e) = &mut st.plant {
            e.key_off(&mut st.cpu);
        }
        power::key_cycle(&mut st.cpu, &mut st.power, &kam)?;
        after_power(st);
        self.restarts += 1;
        Ok(())
    }

    /// The bytes a power loss keeps ([`crate::harness::kept_addrs`]), as a hex string in address
    /// order, with the ranges they come from.
    fn kam_read(&self) -> Response {
        let kam = self.kam()?;
        let cpu = &self.st().cpu;
        let addrs = crate::harness::kept_addrs(cpu, &kam);
        let bytes: String = addrs.iter().map(|&a| format!("{:02X}", cpu.bus.mem[a as usize])).collect();
        let ranges = runs(&addrs).into_iter().map(|(a, b)| Value::from(format!("0x{a:04X}..0x{b:04X}"))).collect();
        Ok(map([("count", addrs.len().into()), ("ranges", Value::List(ranges)), ("bytes", bytes.into())]))
    }

    /// Puts back the kept bytes `kam_read` gave and powers the module off and on keeping them
    /// (the key cycle), so it starts on them as a module whose battery stayed connected.
    fn kam_restore(&mut self, bytes: Vec<u8>) -> Response {
        let kam = self.kam()?;
        let addrs = crate::harness::kept_addrs(&self.st().cpu, &kam);
        check(bytes.len() == addrs.len(), || format!("kam_restore: {} bytes for the {} addresses this strategy keeps (read them with kam_read)", bytes.len(), addrs.len()))?;
        check(self.st().power.key().vpwr(), || "Ignition off".into())?;
        let mem = &mut self.st_mut().cpu.bus.mem;
        for (&a, &b) in addrs.iter().zip(&bytes) {
            mem[a as usize] = b;
        }
        self.key_cycle()?;
        Ok(map([("count", addrs.len().into()), ("time_s", self.now_s().into())]))
    }

    fn charge_sectors(&self) -> Value {
        let plant = self.st().charge.as_deref().filter(|p| p.shaft_scenario().is_some());
        let completed = plant.and_then(|p| p.shaft()).map_or(0, |r| r.completed);
        let rows: Vec<Value> = plant.into_iter().flat_map(|p| p.completed_sectors()).map(|(s, source)| {
            let f = s.fill;
            map([
                ("number", s.number.into()), ("cylinder", s.cylinder.into()),
                ("start_states", s.start_states.into()), ("end_states", s.end_states.into()),
                ("fill_states", f.states.into()), ("raw", f.raw.into()),
                ("source", source.into()), ("air_kg", (f.grams * 0.001).into()),
                ("source_states", f.source_states.map_or(Value::Null, Value::from)),
                ("source_writer", f.source_writer.map_or(Value::Null, |a| a.to_string().into())),
                ("start_rpm", s.start_rpm.into()), ("end_rpm", s.end_rpm.into()),
                ("dyno_nm", s.dyno_nm.into()), ("accessory_nm", s.accessory_nm.into()), ("load_nm", s.load_nm.into()),
                ("dyno_j", s.dyno_j.into()), ("accessory_j", s.accessory_j.into()),
                ("brake_j", s.brake_j.into()), ("load_j", s.load_j.into()),
                ("misfire", s.misfire.into()),
            ])
        }).collect();
        map([
            ("configured", plant.is_some().into()), ("capacity", (crate::charge::SECTOR_HISTORY as u64).into()),
            ("completed", completed.into()), ("omitted", (completed - rows.len() as u64).into()),
            ("sectors", Value::List(rows)),
        ])
    }

    fn charge_status(&self) -> Value {
        use crate::charge::{CycleStatus, ShaftStatus};
        let Some(p) = &self.st().charge else { return map([("attached", false.into())]) };
        let profile = p.profile();
        let shaft = p.shaft_scenario().map_or(Value::Null, |src| {
            let Some(r) = p.shaft() else { return map([("scenario", src.into()), ("status", "waiting".into())]) };
            let state = match r.status {
                ShaftStatus::Running => "running",
                ShaftStatus::Stalled => "stalled",
                ShaftStatus::Limit => "limit",
                ShaftStatus::Stale => "stale",
                ShaftStatus::LostSignal => "lost_signal",
                ShaftStatus::Invalid => "invalid",
            };
            map([
                ("scenario", src.into()), ("status", state.into()), ("origin_states", r.origin_states.into()),
                ("stale_after_states", r.stale_after_states.map_or(Value::Null, Value::from)),
                ("rpm", r.rpm.into()), ("angle_deg", r.angle_deg.into()), ("kinetic_j", r.kinetic_j.into()),
                ("dyno_j", r.dyno_j.into()), ("accessory_j", r.accessory_j.into()),
                ("brake_j", r.brake_j.into()), ("load_j", r.load_j.into()), ("completed", r.completed.into()),
                ("burned", r.burned.into()), ("air_kg", r.air_kg.into()),
                ("last_cylinder", r.last_cylinder.map_or(Value::Null, Value::from)),
                ("latched_states", r.latched_states.into()), ("latched_raw", r.latched_raw.into()),
                ("sector", p.sector().map_or(Value::Null, |s| map([
                    ("start_states", s.start_states.into()), ("cylinder", s.cylinder.into()),
                    ("source", s.source.into()),
                    ("source_states", s.fill.source_states.map_or(Value::Null, Value::from)),
                    ("source_writer", s.fill.source_writer.map_or(Value::Null, |a| a.to_string().into())),
                    ("start_rpm", s.start_rpm.into()), ("brake_nm", s.brake_nm.into()),
                    ("dyno_nm", s.dyno_nm.into()), ("accessory_nm", s.accessory_nm.into()),
                    ("load_nm", s.load_nm.into()),
                    ("misfire", s.misfire.into()),
                ]))),
            ])
        });
        let engine = p.engine_info().map_or(Value::Null, |(id, src)| {
            let (status, point) = match p.cycle_at(self.st().cpu.states) {
                CycleStatus::Detached | CycleStatus::Waiting => ("waiting", Value::Null),
                CycleStatus::Stopped => ("stopped", Value::Null),
                CycleStatus::Stale => ("stale", Value::Null),
                CycleStatus::SpeedUnobserved => ("speed_unobserved", Value::Null),
                CycleStatus::SpeedStale => ("speed_stale", Value::Null),
                CycleStatus::Invalid => ("invalid", Value::Null),
                CycleStatus::Point(c) => ("conditional", map([
                    ("air_kg", Value::Num(c.input.m_air)), ("rpm", Value::Num(c.input.rpm)),
                    ("work_j", Value::Num(c.output.work_j)), ("peak_pa", Value::Num(c.output.pmax_pa)),
                    ("fuel_heat_j", Value::Num(c.output.q_fuel_j)), ("wall_heat_j", Value::Num(c.output.q_wall_j)),
                    ("misfire", c.output.misfire.into()), ("brake_nm", Value::Num(c.brake_nm)),
                ])),
            };
            map([("id", id.into()), ("scenario", src.into()), ("status", status.into()), ("point", point)])
        });
        let now = self.st().cpu.states;
        let saved_copy = p.saved_copy().map_or(Value::Null, |c| map([
            ("read_states", c.read_states.into()), ("states", c.states.into()), ("raw", c.raw.into()),
            ("fill_states", c.fill.map_or(Value::Null, |f| f.states.into())),
            ("source_states", c.fill.and_then(|f| f.source_states).map_or(Value::Null, Value::from)),
            ("source_writer", c.fill.and_then(|f| f.source_writer).map_or(Value::Null, |a| a.to_string().into())),
        ]));
        let speed_update = p.speed_update().map_or(Value::Null, |s| map([
            ("writer", s.writer.to_string().into()),
            ("states", s.states.into()), ("raw", s.raw.into()),
            ("age_states", now.checked_sub(s.states).map_or(Value::Null, Value::from)),
        ]));
        let fill = p.fill().map_or(Value::Null, |f| map([
            ("states", f.states.into()), ("raw", f.raw.into()), ("reference", f.reference.into()),
            ("age_states", now.checked_sub(f.states).map_or(Value::Null, Value::from)),
            ("speed_states", f.speed_states.map_or(Value::Null, Value::from)),
            ("speed_writer", f.speed_writer.map_or(Value::Null, |a| a.to_string().into())),
            ("speed_age_states", f.speed_age_at(f.states).map_or(Value::Null, Value::from)),
            ("speed_age_now_states", f.speed_age_at(now).map_or(Value::Null, Value::from)),
            ("source_states", f.source_states.map_or(Value::Null, Value::from)),
            ("source_writer", f.source_writer.map_or(Value::Null, |a| a.to_string().into())),
            ("source_age_states", f.source_age_at(f.states).map_or(Value::Null, Value::from)),
            ("source_age_now_states", f.source_age_at(now).map_or(Value::Null, Value::from)),
            ("load_q15", f.load_q15.into()), ("saturated", f.saturated.into()),
            ("speed_raw", f.speed_raw.into()), ("rpm", Value::Num(f.rpm)),
            ("grams_inferred", Value::Num(f.grams)), ("cyl_air_kgh_inferred", Value::Num(f.cyl_air_kgh)),
            ("source", p.source().map_or(Value::Null, |s| s.into())),
        ]));
        map([
            ("attached", true.into()), ("name", profile.name.clone().into()), ("src", profile.src.clone().into()),
            ("litres", Value::Num(profile.litres)), ("cylinders", profile.cylinders.into()),
            ("valves_per_cylinder", profile.valves_per_cylinder.into()),
            ("engine", engine),
            ("shaft", shaft),
            ("feedback_pins", p.feedback_pins().into()),
            ("feedback_active", p.feedback_active().into()),
            ("speed_update", speed_update),
            ("saved_copy", saved_copy),
            ("max_age_states", p.max_age_states().map_or(Value::Null, Value::from)),
            ("max_speed_age_states", p.max_speed_age_states().map_or(Value::Null, Value::from)),
            ("publications", p.publications().into()), ("rejected", p.rejected().into()), ("fill", fill),
        ])
    }

    fn info(&self) -> Value {
        let (img, st) = (self.img(), self.st());
        let hooks = st.cursor.hooks();
        let func_hook = |h: Option<tables::FuncHook>| h.map_or(Value::Null, |h| hex(h.entry));
        map([
            ("name", img.name.clone().into()),
            ("size", img.bytes.len().into()),
            ("rom_start", hex(st.cpu.bus.rom_start)),
            ("rom_end", hex(st.cpu.bus.rom_end)),
            ("image_first", hex(img.first)),
            ("image_last", hex(img.last)),
            // The CPU bank of each file slot, in the export's order (empty on an 8061 image).
            ("bank_map", Value::List(img.info.bank_map.iter().map(|&b| Value::from(b)).collect())),
            ("short_bank", img.layout.as_ref().and_then(|l| l.short).map_or(Value::Null, Value::from)),
            // Active machine rate, not a frequency inferred from the dump size or its identity.
            ("states_per_second", st.cpu.states_per_second().into()),
            ("clock_source", if img.rate_override.is_some() {
                "load"
            } else if img.ledger.as_ref().and_then(|l| l.machine.states_per_second).is_some() {
                "ledger"
            } else {
                "default"
            }.into()),
            (
                "hooks",
                map([
                    ("table", hooks.table.map_or(Value::Null, |h| hex(h.pc))),
                    ("byte_function", func_hook(hooks.byte_fn)),
                    ("word_function", func_hook(hooks.word_fn)),
                ]),
            ),
            // Gate: CONSUMERS[definition] "session info.definition".
            ("definition", img.definition.as_ref().map(|d| d.name.clone()).into()),
            ("definition_match", match_value(&img.matched)),
            ("a9l_features", [Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine].iter().all(|c| img.has(*c)).into()),
            ("ledger", img.ledger.as_ref().map(|l| l.key.to_string()).into()),
            ("ledger_source", img.located.source().into()),
            ("ledger_state", img.located.state().into()),
            ("capabilities", Capability::ALL.iter().filter(|c| img.has(**c)).map(|c| c.name()).collect::<Vec<_>>().into()),
            ("identity", identity_value(&img.identity)),
            ("dcl", link_value(st)),
            ("plant", st.plant.kind().name().into()),
            ("time_s", self.now_s().into()),
            ("states", st.cpu.states.into()),
            ("instructions", st.cpu.stats.instructions.into()),
            ("pc", hex(st.cpu.pc)),
            ("fetch_pc", crate::debug::code_at(&st.cpu).addr(self.banked()).to_string().into()),
            ("edits", st.edits.len().into()),
            ("pats", self.pats_value()),
            ("snapshots", self.snapshots.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>().into()),
        ])
    }

    // -------------------------------------------------------------------------- PATS (EEC-V V4d)

    /// Lays the strategy's PATS route for the key's transponder (`[profile.pats]`, eec-v.md §3.7):
    /// with a valid key, route (c)'s switch and its checksum balance as host patches, route (b)'s
    /// held RAM; with none or a wrong key, nothing, and the strategy's own logic decides. Route
    /// (d) changes nothing in the module: the PATS module is a node on the machine's SCP bus,
    /// which answers the strategy's query for whatever key is in the lock (it is on the bus under
    /// every route of a profile that describes it). Called at load and reset (the patches were
    /// cleared with the machine), and when the transponder or the route changes (route (b)
    /// follows at once; route (c)'s patch is laid or lifted at once too; the module answers the
    /// next query for the new key).
    // Gate: CONSUMERS[pats] "session pats route".
    fn lay_pats_route(&mut self) {
        self.lift_patches();
        let Some(loaded) = self.loaded.as_mut() else { return };
        let st = &mut loaded.state;
        st.host_patches.clear();
        st.pats_hold.clear();
        let Some(l) = loaded.image.ledger.as_ref().filter(|l| l.profile.has(Capability::Pats)) else { return };
        let Some(p) = l.profile.pats.as_ref() else { return };
        if let (Some(m), Some(c)) = (p.module.as_ref(), st.cpu.bus.x65.as_deref_mut().and_then(|x| x.scp.as_deref_mut())) {
            c.set_node(m.node(self.transponder));
        }
        if self.transponder != crate::power::Transponder::Valid {
            return;
        }
        match self.pats_route.unwrap_or(p.route) {
            crate::ledger::PatsRoute::Variant | crate::ledger::PatsRoute::Module => {}
            crate::ledger::PatsRoute::State => st.pats_hold = l.machine.pats_state.iter().map(|w| w.at).collect(),
            crate::ledger::PatsRoute::Switch => {
                let Some(off) = p.off else { return };
                let mut patches = vec![(off.switch, off.value)];
                if let Some(b) = off.balance {
                    if let Some(word) = self.balance_word(off.switch, off.value, b) {
                        patches.push((b, word as u8));
                        patches.push((b.offset(1), (word >> 8) as u8));
                    }
                }
                let st = self.st_mut();
                for (at, new) in patches {
                    // The boot bank as `None`, as the export names its bytes.
                    let at = Addr { bank: at.bank.filter(|&b| b != crate::image::BOOT_BANK), addr: at.addr };
                    let old = st.cpu.bus.rom_at(at);
                    if old != new {
                        st.host_patches.push(crate::runtime::HostPatch { at, old, new });
                        write_rom(&mut st.cpu, at, &[new]);
                    }
                }
            }
        }
    }

    /// The word at `balance` that keeps the strategy's code checksum where it is with `switch`
    /// set to `value`: the checksum moves by the patch, the word takes the move back (a delta, so
    /// a sum that was not zero stays as it was). `None` on an image with no banks (an 8061) or no
    /// checksum found, or a `balance` that is not an even word the checksum sums (as
    /// `fix_checksum` requires).
    fn balance_word(&self, switch: Addr, value: u8, balance: Addr) -> Option<u16> {
        let img = self.img();
        let current = self.current_image()?;
        let (_, mut banks) = crate::image::classify_with_layout(&current, img.layout.as_ref()).ok()?;
        if banks.is_empty() || !img.contains(balance, 2) {
            return None;
        }
        let (before, ranges) = crate::image::code_checksum(&banks)?;
        let default_bank = if banks.len() > 1 { 1 } else { banks[0].0 };
        let bb = balance.bank.unwrap_or(crate::image::BOOT_BANK);
        if !ranges.iter().any(|&(b, end)| b.unwrap_or(default_bank) == bb && balance.addr >= 0x2000 && (balance.addr - 0x2000).is_multiple_of(2) && balance.addr <= end) {
            return None;
        }
        let bank = switch.bank.unwrap_or(crate::image::BOOT_BANK);
        let view = banks.iter_mut().find(|(b, _)| *b == bank)?;
        *view.1.get_mut(switch.addr as usize)? = value;
        let after = crate::image::code_checksum(&banks)?.0;
        let bus = &self.st().cpu.bus;
        let old = u16::from_le_bytes([bus.rom_at(balance), bus.rom_at(balance.offset(1))]);
        Some(old.wrapping_sub(after.wrapping_sub(before)))
    }

    /// Takes the host patches off the ROM (the bytes under them back, last laid first) and forgets
    /// them, so an edit or a checksum sees the image's own bytes.
    fn lift_patches(&mut self) {
        if let Some(l) = self.loaded.as_mut() {
            let st = &mut l.state;
            for p in std::mem::take(&mut st.host_patches).into_iter().rev() {
                write_rom(&mut st.cpu, p.at, &[p.old]);
            }
        }
    }

    /// Runs `f` with the host patches lifted, then lays the route again from the bytes as `f`
    /// left them (an edit to the switch or the balance word is seen, not overwritten).
    pub(super) fn patches_lifted<R>(&mut self, f: impl FnOnce(&mut Session) -> R) -> R {
        self.lift_patches();
        let r = f(self);
        self.lay_pats_route();
        r
    }

    /// The loaded strategy's PATS profile, with the capability.
    fn pats_profile(&self) -> Option<&crate::ledger::PatsProfile> {
        self.image()?.ledger.as_ref().filter(|l| l.profile.has(Capability::Pats))?.profile.pats.as_ref()
    }

    /// The `pats` field of `info`: the route in use (and the ledger's, where a session chose
    /// another), the transponder, what is laid and, for a profile with a PATS module, the queries
    /// the strategy has sent it and its last answer.
    fn pats_value(&self) -> Value {
        let st = self.st();
        let profile = self.pats_profile();
        let route = profile.map(|p| self.pats_route.unwrap_or(p.route).name());
        let mut fields = vec![
            ("route", route.into()),
            ("ledger_route", profile.map(|p| p.route.name()).into()),
            ("transponder", self.transponder.name().into()),
            ("patches", Value::List(st.host_patches.iter().map(|p| map([("addr", p.at.to_string().into()), ("old", (p.old as u64).into()), ("new", (p.new as u64).into())])).collect())),
            ("held", st.pats_hold.len().into()),
        ];
        if let (Some(m), Some(c)) = (profile.and_then(|p| p.module.as_ref()), st.cpu.bus.x65.as_deref().and_then(|x| x.scp.as_deref())) {
            let queries: Vec<&crate::scp::Sent> = c.log.iter().filter(|s| s.bytes.starts_with(&m.query)).collect();
            let answer: Value = queries.last().and_then(|s| s.reply.first()).map(|&b| u64::from(b)).into();
            fields.push(("module", map([("queries", queries.len().into()), ("answer", answer), ("frames", c.frames.into())])));
        }
        Value::Map(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    /// The `set_pats_route` command: the route in place of the ledger's, one its profile has the
    /// data for; `None` is the ledger's again.
    /// The engine and vehicle files chosen for the engine plant (`None` fields: the ledger's links).
    pub fn plant_files(&self) -> &crate::engine::PlantFiles {
        &self.plant_files
    }

    /// The engine files this strategy can run on (a `[plant]`, its cylinder count) and the vehicle
    /// files, by id; `None` without an image whose ledger declares the engine plant.
    // Gate: CONSUMERS[engine] "session plant_files".
    pub fn plant_file_offer(&self) -> Option<(Vec<String>, Vec<String>)> {
        let l = self.image()?.ledger.clone().filter(|l| l.profile.has(Capability::Engine))?;
        let (engines, vehicles) = crate::engine::plant_file_ids(&l);
        let fits = |id: &String| crate::engine::plant_def_on(&l, &crate::engine::PlantFiles { engine: Some(id.clone()), vehicle: None }).is_ok();
        Some((engines.into_iter().filter(fits).collect(), vehicles))
    }

    /// `plant_files`: the engine and vehicle files the engine plant runs this strategy on (`None`:
    /// the ledger's link), checked by building the plant on them first, so a refusal changes
    /// nothing. A running engine plant is rebuilt on them at once (the engine stops, as a swap
    /// does). The reply names the files in use and those on offer ([`Session::plant_file_offer`]).
    // Gate: CONSUMERS[engine] "session plant_files".
    fn set_plant_files(&mut self, engine: Option<String>, vehicle: Option<String>) -> Response {
        let l = self.need(Capability::Engine, "plant_files", "")?;
        let files = crate::engine::PlantFiles { engine, vehicle };
        let built = EngineSim::on_files(&l, &files).map_err(|e| format!("plant_files: {e}"))?;
        self.plant_files = files;
        if self.st().plant.kind() == PlantKind::Engine {
            self.set_plant(PlantKind::None)?;
            self.set_plant(PlantKind::Engine)?;
        }
        let (engines, vehicles) = self.plant_file_offer().unwrap_or_default();
        let list = |v: Vec<String>| Value::List(v.into_iter().map(Value::from).collect());
        Ok(map([
            ("engine", built.cfg.engine_id.clone().into()),
            ("vehicle", built.cfg.vehicle.as_ref().map(|v| v.id.clone()).into()),
            ("chosen", (self.plant_files != crate::engine::PlantFiles::default()).into()),
            ("engines", list(engines)),
            ("vehicles", list(vehicles)),
        ]))
    }

    pub(super) fn set_pats_route(&mut self, route: Option<crate::ledger::PatsRoute>) -> Response {
        use crate::ledger::PatsRoute;
        let p = self.pats_profile().ok_or("No immobiliser profile for this strategy")?;
        let has_bus = self.st().cpu.bus.x65.as_deref().is_some_and(|x| x.scp.is_some());
        let state = self.image().and_then(|i| i.ledger.as_ref()).is_some_and(|l| !l.machine.pats_state.is_empty());
        let ok = match route {
            None => true,
            Some(r) if r == p.route => true,
            Some(PatsRoute::Switch) => p.off.is_some(),
            Some(PatsRoute::Module) => p.module.is_some() && has_bus,
            Some(PatsRoute::State) => state,
            Some(PatsRoute::Variant) => false,
        };
        check(ok, || format!("the strategy's [profile.pats] has no data for route {:?}", route.map_or("ledger", PatsRoute::name)))?;
        self.pats_route = route;
        self.lay_pats_route();
        Ok(self.pats_value())
    }

    /// The `set_transponder` command: the key's transponder from now on, the route laid again.
    pub(super) fn set_transponder(&mut self, t: crate::power::Transponder) -> Response {
        self.transponder = t;
        if self.loaded.is_some() {
            self.lay_pats_route();
            Ok(self.pats_value())
        } else {
            Ok(map([("transponder", t.name().into())]))
        }
    }

    /// The DUCE's HLOS state on an 8065: (entered, the write fault on); `None` on an 8061.
    pub fn hlos(&self) -> Option<(bool, bool)> {
        self.cpu()?.bus.x65.as_deref().map(|x| (x.hlos.entered, x.hlos.writes_stopped))
    }

    /// The key's transponder.
    pub fn transponder(&self) -> crate::power::Transponder {
        self.transponder
    }

    // -------------------------------------------------------------------------- the key and the phase

    /// The ignition key and the module's power.
    pub fn power(&self) -> Option<&ModulePower> {
        self.state().map(|s| &s.power)
    }

    /// The same, to change what no command sets (a test's brown-out threshold).
    pub fn power_mut(&mut self) -> Option<&mut ModulePower> {
        self.loaded.as_mut().map(|l| &mut l.state.power)
    }

    /// The `key` command: its fields as a release, the key turned, and for `until` the machine
    /// run until the key springs back (the engine runs, or `max_s` passes). A START that did not
    /// start the engine is reported (`started: false`), not refused, because the machine ran.
    // Gate: CONSUMERS[key_cycle] "session key" (through RoutineHost::set_key: Off and Acc only).
    fn key_cmd(&mut self, position: KeyPosition, hold_s: Option<f64>, hold: bool, release: bool, until: bool, max_s: Option<f64>) -> Response {
        let rel = key_release(position, hold_s, hold, release, until, max_s)?;
        let t0 = self.st().cpu.states;
        RoutineHost::set_key(self, position, rel)?;
        let mut out = self.key_status();
        if until {
            // The key may already be back: apply_key's gate hands it back at once when the engine
            // runs, or when max_s is under one machine state. Then no time runs.
            if let Some(power::Hold::UntilRunning { deadline }) = self.st().power.hold() {
                // The key springs back at the gate once the deadline passes; the end is a backstop.
                let second = self.st().cpu.states_per_second();
                self.advance(RunLimit { end: Some(deadline + second), key_back: true, ..RunLimit::default() });
            }
            let st = self.st();
            let started = st.plant.running();
            let back = st.power.events().iter().rev().find_map(|e| match *e {
                PowerEvent::Key { state, from: KeyPosition::Start, to: KeyPosition::On } if state >= t0 => Some(state),
                _ => None,
            });
            let sps = st.cpu.states_per_second();
            let crank_s = back.map(|b| (b - t0) as f64 / sps as f64);
            let transitions: Vec<Value> = st.phase.since_state(t0).map(|&(s, p)| transition(s, p, sps)).collect();
            out = self.key_status();
            if let Value::Map(m) = &mut out {
                m.push(("started".into(), started.into()));
                m.push(("crank_s".into(), if started { crank_s.into() } else { Value::Null }));
                m.push(("transitions".into(), Value::List(transitions)));
                if !started {
                    m.push(("reason".into(), format!("the engine did not run within {} s", max_s.unwrap_or(DEFAULT_START_MAX_S)).into()));
                }
            }
        }
        Ok(out)
    }

    /// The `key` response: where the key is, the module's power, the starter and the phase now.
    fn key_status(&self) -> Value {
        let st = self.st();
        let r = self.phase().expect("a state");
        map([
            ("position", st.power.key().name().into()),
            ("module_on", st.power.module_on().into()),
            ("starter", st.power.key().starter().into()),
            ("phase", r.phase.name().into()),
            ("time_s", self.now_s().into()),
        ])
    }

    /// The `phase` command. Without the ledger's phase profile the phase comes from the engine
    /// plant or the module's power, marked `estimated`.
    // Gate: CONSUMERS[phase] "session phase" (Estimated without it).
    fn phase_cmd(&self, history: bool) -> Response {
        let img = self.img();
        if let (true, Err(e)) = (img.has(Capability::Phase), &img.phase_profile) {
            return Err(format!("phase: the phase profile does not resolve: {e}"));
        }
        let r = self.phase().expect("a state");
        let mut v = phase_value(&r);
        if history {
            if let Value::Map(m) = &mut v {
                let st = self.st();
                let list = st.phase.since_power_on(&st.power, st.cpu.states_per_second()).into_iter().map(|(t, p)| map([("t", t.into()), ("phase", p.name().into())])).collect();
                m.push(("transitions".into(), Value::List(list)));
            }
        }
        Ok(v)
    }

    // -------------------------------------------------------------------------- running

    /// Runs slot by slot ([`power::slot`]: the plant, the key and the module's power, then the
    /// table cursor and the instruction, or unpowered time) until `limit` says stop.
    fn advance(&mut self, limit: RunLimit) -> RunTotals {
        self.advance_with(limit, &mut crate::runtime::NoHook)
    }

    /// Runs `seconds` of emulated time, ending where [`ModulePower::run_end`] says (so runs
    /// sliced finer end where one run would, as `harness::run_seconds_powered` does).
    fn advance_seconds(&mut self, seconds: f64) -> RunTotals {
        let st = self.st();
        let end = st.power.run_end(st.cpu.states, seconds, st.cpu.states_per_second());
        let t = self.advance(RunLimit { end: Some(end), ..RunLimit::default() });
        let st = self.st_mut();
        let left = st.cpu.states;
        st.power.ran(left, end);
        t
    }

    /// Runs until `limit` or `hook` says stop: a front end's run with its debugger
    /// ([`Runtime::advance_with`]). Nothing without an image.
    pub fn advance_with<H: StepHook>(&mut self, limit: RunLimit, hook: &mut H) -> RunTotals {
        let Some(Loaded { image, state: st }) = self.loaded.as_mut() else { return RunTotals::default() };
        debugging::tap_in(&mut self.debug, &mut st.cpu, &mut self.read_heat);
        let sto_line = image.sto_line();
        let mut counting = Counting { inner: hook, executed: &mut self.executed };
        let t = st.advance_with(sto_line, image.phase_profile.as_ref().ok(), limit, &mut counting);
        debugging::tap_out(&mut self.debug, &mut st.cpu, &mut self.read_heat);
        t
    }

    /// The machine state a routine's grid counts ([`RoutineClock`]): the peripherals' clock.
    fn grid_states(&self) -> u64 {
        self.state().map_or(0, |s| s.cpu.bus.periph.states)
    }

    /// Polls `run` if its grid point is due ([`RoutineClock::due`]), telling it the grid point's
    /// time. Returns whether it polled. Every front end polls routines here.
    pub fn poll_routine(&mut self, run: &mut RoutineRun, clock: &mut RoutineClock) -> bool {
        match clock.due(self.grid_states()) {
            Some(point) => {
                self.routine_now = Some(point);
                run.poll(self);
                true
            }
            None => false,
        }
    }

    fn run(&mut self, len: RunLength) -> Response {
        match len {
            RunLength::Seconds(s) => check(s.is_finite() && s > 0.0 && s <= MAX_RUN_SECONDS, || format!("seconds must be more than 0 and at most {MAX_RUN_SECONDS}"))?,
            RunLength::Instructions(n) => {
                check(n > 0 && n <= MAX_RUN_INSTRUCTIONS, || format!("instructions must be 1 to {MAX_RUN_INSTRUCTIONS}"))?;
                // Unpowered time runs no instructions (build plan D20).
                check(self.st().power.module_on(), || "the ECU is unpowered; run by seconds".into())?;
            }
        }
        // With a breakpoint, watchpoint, interrupt stop or goal set, a run checks them (and the CPU
        // events break_on lists); without, it runs as it always has. A run that ran forgets where
        // the last stop rested either way.
        let log_before = self.log_mark();
        let (t, stop) = if self.debug.armed() {
            self.run_armed(len)
        } else {
            let t = match len {
                RunLength::Seconds(s) => self.advance_seconds(s),
                RunLength::Instructions(n) => self.advance(RunLimit { max: Some(n), ..RunLimit::default() }),
            };
            let rest = crate::debug::code_at(&self.st().cpu);
            self.debug.end(t.instructions, None, rest, false);
            (t, None)
        };
        let st = self.st();
        let mut out = vec![
            ("instructions", t.instructions.into()),
            ("seconds", (t.states as f64 / st.cpu.states_per_second() as f64).into()),
            ("watchdog_resets", t.watchdog_resets.into()),
            ("illegal", t.illegal.into()),
            ("first_illegal", t.first_illegal.map_or(Value::Null, |(a, op)| map([("addr", hex(a)), ("opcode", op.into())]))),
            ("time_s", self.now_s().into()),
            // Where the run rests, in the fetch bank on an 8065 (as the debugger's stops are).
            ("pc", crate::debug::code_at(&st.cpu).addr(self.banked()).to_string().into()),
        ];
        if t.stopped_unpowered {
            out.push(("stopped", "unpowered".into()));
        }
        self.stop_fields(stop.as_ref(), log_before, &mut out);
        Ok(map_vec(out))
    }

    // -------------------------------------------------------------------------- inputs

    fn set_ext(&mut self, channel: u8, counts: u16) -> Response {
        let ch = usize::from(channel);
        check(ch < crate::bus65::CONVERTER_CHANNELS, || "set_ext: channel must be 0-31".into())?;
        let st = self.st_mut();
        check(st.cpu.bus.x65.is_some(), || "set_ext: the 8061 has no external converter".into())?;
        let owned = st.plant.owned_ext() >> ch & 1 != 0;
        st.inputs.ext[ch] = Some(counts);
        apply_inputs(st);
        let seen = crate::ledger::AnalogIn::Ext(ch).seen(&st.cpu);
        Ok(map([("channel", channel.into()), ("counts", counts.into()), ("applied", (!owned).into()), ("seen", seen.into())]))
    }

    fn set_ad(&mut self, channel: u8, counts: u16) -> Response {
        check(channel < 16, || "channel must be 0-15".into())?;
        check(counts <= 1023, || "counts must be 0-1023 (10-bit A/D)".into())?;
        let st = self.st_mut();
        st.inputs.ad[channel as usize] = counts;
        st.inputs.ad_set |= 1 << channel;
        let owned = st.plant.owned_ad() >> channel & 1 == 1;
        // An 8065's channels 13-15 convert once something drives them (`Periph::ad_wide`).
        let wide = channel >= 13 && st.cpu.bus.x65.is_some();
        if wide {
            st.cpu.bus.periph.ad_wide |= 1 << channel;
        }
        apply_inputs(st);
        let note = if owned {
            Value::from("the plant drives this channel; the value is kept and used once the plant stops")
        } else if channel >= 13 && !wide {
            // FACT (Periph::ad_wide): an 8061's channels 13-15 read analog ground.
            Value::from("channels 13-15 are not converted (they read analog ground)")
        } else {
            Value::Null
        };
        Ok(map([("channel", channel.into()), ("counts", counts.into()), ("applied", (!owned).into()), ("note", note)]))
    }

    /// The "HLOS writes stopped" fault (D15, V4e): the DUCE drops every HLOS count write, so its
    /// countdown runs out and it enters HLOS. Needs `Capability::Hlos`. A host setting: a reset
    /// keeps it.
    // Gate: CONSUMERS[hlos] "session stop_hlos_writes".
    pub(super) fn stop_hlos_writes(&mut self, on: bool) -> Result<Value, SessionError> {
        if !self.img().ledger.as_ref().is_some_and(|l| l.profile.has(Capability::Hlos)) {
            return Err(SessionError::Lacks { what: "stop_hlos_writes", cap: Capability::Hlos });
        }
        let x = self.st_mut().cpu.bus.x65.as_deref_mut().ok_or(SessionError::Not8065("stop_hlos_writes"))?;
        x.hlos.writes_stopped = on;
        Ok(map([("hlos_writes_stopped", on.into()), ("hlos", x.hlos.entered.into())]))
    }

    fn set_lsi(&mut self, model: LsiModel) -> Response {
        let x = self.st_mut().cpu.bus.x65.as_deref_mut().ok_or("set_lsi: the image is 8061 code, which has no I/O expander")?;
        x.set_lsi_model(model);
        Ok(map([("lsi_model", model.name().into())]))
    }

    fn set_hsi(&mut self, pins: u8) -> Response {
        let st = self.st_mut();
        st.inputs.hsi = pins;
        st.inputs.hsi_set = true;
        apply_inputs(st);
        let driven = generator_pins(st);
        Ok(map([
            ("requested", pins.into()),
            ("pins", st.cpu.bus.periph.hsi_pins().into()),
            ("driven_elsewhere", driven.into()),
        ]))
    }

    fn set_pip_rpm(&mut self, rpm: f64, pips_per_rev: Option<u8>) -> Response {
        check(rpm.is_finite() && (0.0..=20_000.0).contains(&rpm), || "rpm must be 0-20000 (0 = off)".into())?;
        let ppr = pips_per_rev.unwrap_or_else(|| self.pips_per_rev_default());
        let sps = self.st().cpu.states_per_second();
        check((1..=16).contains(&ppr), || "pips_per_rev must be 1-16 (a V8 has 4, a V6 3, a four-cylinder 2)".into())?;
        let st = self.st_mut();
        check(st.feedback_pins() & 1 == 0, || "charge feedback owns PIP".into())?;
        check(st.plant.driven_hsi() & 1 == 0, || "the plant drives PIP (HSI0); use the engine command instead".into())?;
        // Below 1 RPM the wave is off, as before pips_per_rev existed.
        let hz = if rpm < 1.0 { 0.0 } else { rpm / 60.0 * ppr as f64 };
        st.inputs.wave_hz[0] = hz;
        st.inputs.pulse_states[0] = None;
        st.inputs.pips_per_rev = ppr;
        apply_inputs(st);
        Ok(map([("rpm", rpm.into()), ("pips_per_rev", ppr.into()), ("hz", hz.into()), ("half_period_states", wave_half_period(hz, sps).into())]))
    }

    fn set_hsi_wave(&mut self, pin: u8, hz: f64) -> Response {
        check(pin < 8, || "pin must be 0-7 (HSI0-HSI7)".into())?;
        check(hz.is_finite() && (0.0..=MAX_WAVE_HZ).contains(&hz), || format!("hz must be 0-{MAX_WAVE_HZ} (0 = off)"))?;
        let st = self.st_mut();
        check(st.feedback_pins() >> pin & 1 == 0, || format!("charge feedback owns HSI{pin}"))?;
        check(st.plant.driven_hsi() >> pin & 1 == 0, || format!("the plant drives HSI{pin}; choose the plant none first"))?;
        st.inputs.wave_hz[pin as usize] = hz;
        st.inputs.pulse_states[pin as usize] = None;
        apply_inputs(st);
        let half = st.cpu.bus.periph.hsi_square_wave(pin);
        Ok(map([("pin", pin.into()), ("hz", hz.into()), ("half_period_states", half.into())]))
    }

    fn set_hsi_pulse(&mut self, pin: u8, high: u32, low: u32) -> Response {
        check(pin < 8, || "pin must be 0-7 (HSI0-HSI7)".into())?;
        check(high > 0 && low > 0, || "high_states and low_states must both be positive".into())?;
        let st = self.st_mut();
        let hz = st.cpu.states_per_second() as f64 / (f64::from(high) + f64::from(low));
        check(hz <= MAX_WAVE_HZ, || format!("pulse frequency exceeds {MAX_WAVE_HZ} Hz"))?;
        check(st.feedback_pins() >> pin & 1 == 0, || format!("charge feedback owns HSI{pin}"))?;
        check(st.plant.driven_hsi() >> pin & 1 == 0, || format!("the plant drives HSI{pin}; choose the plant none first"))?;
        st.inputs.wave_hz[pin as usize] = hz;
        st.inputs.pulse_states[pin as usize] = Some((high, low));
        apply_inputs(st);
        Ok(map([("pin", pin.into()), ("hz", hz.into()), ("high_states", high.into()), ("low_states", low.into())]))
    }

    fn inputs(&self) -> Value {
        let st = self.st();
        let p = &st.cpu.bus.periph;
        let plant_pins = st.plant.driven_hsi() | st.feedback_pins();
        // Observable pin activity, not requested wave rates, ownership,
        // future scheduled levels or proof that the controller read them.
        let activity: Vec<Value> = p.hsi_edges.iter().enumerate()
            .filter(|(_, ring)| ring.total() != 0)
            .map(|(pin, ring)| {
                let recent = ring.recent(4).map(|e| map([
                    ("states", e.state.into()), ("high", e.high.into()),
                ])).collect();
                map([("pin", (pin as u8).into()), ("total", ring.total().into()), ("recent", Value::List(recent))])
            }).collect();
        let waves: Vec<Value> = (0..8u8)
            .filter(|&pin| p.hsi_square_wave(pin) != 0)
            .map(|pin| {
                let half = p.hsi_square_wave(pin);
                let low = p.hsi_pulse_low(pin);
                let source = if st.feedback_pins() >> pin & 1 == 1 { "seed" } else if plant_pins >> pin & 1 == 1 { "plant" } else { "input" };
                if low != 0 {
                    return map([
                        ("pin", pin.into()),
                        ("hz", (p.states_per_second as f64 / (half as f64 + low as f64)).into()),
                        ("high_states", half.into()),
                        ("low_states", low.into()),
                        ("source", source.into()),
                    ]);
                }
                map([
                    ("pin", pin.into()),
                    ("hz", (p.states_per_second as f64 / (2.0 * half as f64)).into()),
                    ("half_period_states", half.into()),
                    ("source", source.into()),
                ])
            })
            .collect();
        let ports: Vec<Value> = st.cpu.bus.input_ports.iter().map(|&(a, v)| map([("addr", hex(a)), ("value", v.into())])).collect();
        let i = &st.inputs;
        let converter = st.cpu.bus.x65.as_deref().map_or(Value::Null, |x| {
            let seen: Vec<u16> = (0..x.converter.len()).map(|n| x.converter_seen(n)).collect();
            let requested = i.ext.iter().map(|v| v.map_or(Value::Null, Value::from)).collect();
            map([("seen", seen.into()), ("requested", Value::List(requested)), ("owned", st.plant.owned_ext().into())])
        });
        map([
            ("plant", st.plant.kind().name().into()),
            ("converter", converter),
            ("ad", p.ad_inputs.to_vec().into()),
            ("ad_set", i.ad.to_vec().into()),
            ("owned_ad", st.plant.owned_ad().into()),
            ("hsi_pins", p.hsi_pins().into()),
            ("hsi_activity", Value::List(activity)),
            ("hsi_set", i.hsi.into()),
            ("owned_hsi", plant_pins.into()),
            ("pip_rpm", if st.feedback_pins() & 1 != 0 && st.charge.as_ref().is_some_and(|p| p.feedback_active()) {
                Value::Null // No fixed-rate PIP generator after handoff.
            } else { (i.wave_hz[0] * 60.0 / i.pips_per_rev as f64).into() }),
            ("pips_per_rev", i.pips_per_rev.into()),
            ("waves", Value::List(waves)),
            ("wave_hz_set", i.wave_hz.to_vec().into()),
            ("input_ports", Value::List(ports)),
        ])
    }

    fn outputs(&mut self, last: Option<usize>) -> Response {
        let n = last.unwrap_or(DEFAULT_OUTPUTS);
        check(n <= MAX_OUTPUT_HISTORY, || format!("last must be 0-{MAX_OUTPUT_HISTORY}"))?;
        let sto_line = self.sto_line();
        let st = self.st_mut();
        harvest(st, sto_line);
        let sps = st.cpu.states_per_second() as f64;
        let secs = |s: u64| Value::from(s as f64 / sps);
        let o = &st.outputs;
        let lso: Vec<Value> = o.lso.iter().skip(o.lso.len().saturating_sub(n)).map(|c| map([("t", secs(c.state)), ("value", c.value.into())])).collect();
        let hso: Vec<Value> = o
            .hso
            .iter()
            .skip(o.hso.len().saturating_sub(n))
            .map(|e| map([("t", secs(e.state)), ("cmd", e.cmd.into()), ("time", e.time.into())]))
            .collect();
        let p = &st.cpu.bus.periph;
        Ok(map([
            ("lso", p.lso.into()),
            ("bidi", p.bidir_out.into()),
            ("hso_pins", p.hso_pins.into()),
            ("lso_total", o.lso_total.into()),
            ("hso_total", o.hso_total.into()),
            ("hso_lost", o.hso_lost.into()),
            ("lso_changes", Value::List(lso)),
            ("hso_commands", Value::List(hso)),
        ]))
    }

    fn set_plant(&mut self, kind: PlantKind) -> Response {
        check(kind == PlantKind::None || self.st().feedback_pins() == 0, || "detach charge feedback before attaching a plant".into())?;
        const HINT: &str = "; use set_ad, set_hsi, set_pip_rpm and set_hsi_wave instead";
        // Gate: CONSUMERS[bench] "session plant bench", CONSUMERS[engine] "session plant engine".
        let profile = match kind {
            PlantKind::None => None,
            PlantKind::Bench => Some(self.need(Capability::Bench, "plant bench", HINT)?),
            PlantKind::Engine => Some(self.need(Capability::Engine, "plant engine", HINT)?),
        };
        let ledger = self.img().ledger.clone();
        // The engine plant needs the engine file the ledger links (no link, no plant): built
        // before the old plant leaves, so a refusal changes nothing.
        let engine = match (kind, &ledger) {
            (PlantKind::Engine, Some(l)) if self.st().plant.kind() != kind => {
                Some(EngineSim::on_files(l, &self.plant_files).map_err(|e| format!("plant engine: {e}"))?)
            }
            _ => None,
        };
        let st = self.st_mut();
        if st.plant.kind() != kind {
            match &mut st.plant {
                Plant::Engine(e) => {
                    // The engine leaves: stop its crank signal and road-speed pulses.
                    e.key_off(&mut st.cpu);
                    if let Some(vss) = e.cfg.ledger.engine().vss_hsi {
                        st.cpu.bus.periph.set_hsi_square_wave(vss, 0);
                    }
                }
                // The bench leaves: its IDM heartbeat stops.
                Plant::Bench(b) => b.leave(&mut st.cpu),
                Plant::None => {}
            }
            // The plant's input ports go with it (the next plant sets its own on its first update).
            let ports = st.plant.owned_ports();
            st.cpu.bus.input_ports.retain(|(a, _)| !ports.contains(a));
            st.plant = match kind {
                PlantKind::None => Plant::None,
                PlantKind::Bench => {
                    let bench = profile.as_ref().and_then(|l| l.profile.bench.as_ref()).expect("declared");
                    // The bench's in-range sensors (as the UI does); they can be moved afterwards.
                    for &(input, v) in &bench.koeo_ad {
                        match input {
                            crate::ledger::AnalogIn::Ad(ch) => st.inputs.ad[ch] = v,
                            // A converter channel is not an A/D input the UI holds: set it once.
                            crate::ledger::AnalogIn::Ext(_) => input.put(&mut st.cpu, v),
                        }
                    }
                    Plant::Bench(BenchPlant::from_profile(bench))
                }
                PlantKind::Engine => Plant::Engine(Box::new(engine.expect("checked above"))),
            };
            // The new plant learns where the key is (build plan D19).
            st.plant.set_supply(st.power.supply());
            apply_inputs(st);
        }
        let st = self.st();
        Ok(map([
            ("plant", kind.name().into()),
            ("owned_ad", st.plant.owned_ad().into()),
            ("owned_hsi", st.plant.owned_hsi().into()),
        ]))
    }

    fn engine_cmd(&mut self, s: EngineSettings) -> Response {
        let st = self.st_mut();
        let Plant::Engine(e) = &mut st.plant else {
            return Err("the plant is not the engine (send {\"cmd\":\"plant\",\"plant\":\"engine\"} first)".into());
        };
        // Nothing cranks or runs the engine with the ignition off (build plan D19).
        if let Some(m) = s.mode {
            power::engine_mode_allowed(st.power.key(), m)?;
        }
        apply_engine_settings(e, &st.cpu, &s)?;
        let st = self.st();
        let Plant::Engine(e) = &st.plant else { unreachable!("checked above") };
        // The engine's ledger declares a dashboard (engine requires it): its spark_adv reading is
        // the module's commanded advance (on A9L, Saftot).
        // Gate: CONSUMERS[dashboard] "session engine commanded spark".
        Ok(engine_status(e, e.cfg.ledger.dashboard().map(|d| DashboardReadings::read_with(d, None, &st.cpu).spark_adv)))
    }

    // -------------------------------------------------------------------------- module readings and codes

    /// What the strategy has learned of its automatic's ratios (`[readings] gear_ratios` and the
    /// rest, with or without the dashboard capability); `None` without them or with the module
    /// unpowered (its RAM is lost).
    pub fn ratio_learning(&self) -> Option<crate::ledger::LearnedRatios> {
        let Loaded { image, state } = self.loaded.as_ref()?;
        let l = image.profile()?.ratio_learning.as_ref()?;
        state.power.module_on().then(|| l.read(&state.cpu))
    }

    fn readings_value(&self) -> Response {
        // Gate: CONSUMERS[dashboard] "session readings".
        let l = self.need(Capability::Dashboard, "readings", "")?;
        let d = l.profile.dashboard.as_ref().expect("declared");
        let phase = self.image().and_then(|i| i.phase_profile.as_ref().ok());
        let r = DashboardReadings::read_with(d, phase, &self.st().cpu);
        Ok(map([
            ("rpm", r.rpm.into()),
            ("cranking", r.cranking.into()),
            ("underspeed", r.underspeed.into()),
            ("synced", r.synced.into()),
            // null where the profile maps no sequential-fuel flag (§4.13).
            ("fuel_in_sync", if d.fuel_in_sync.is_some() { r.fuel_in_sync.into() } else { Value::Null }),
            ("ect_f", r.ect_f.into()),
            ("act_f", r.act_f.into()),
            ("vbat", r.vbat.into()),
            ("bp_inhg", r.bp_inhg.into()),
            ("maf", r.maf.into()),
            ("spark_adv", r.spark_adv.into()),
            ("pw_ms", r.pw_ms.into()),
            ("lambse1", r.lambse1.into()),
            ("closed_loop", r.closed_loop.into()),
            ("load", r.load.into()),
            // null where the profile maps no lug timer (RUTH R4) or no boost loop (F3).
            ("lugtmr", r.lugtmr.map(u64::from).into()),
            ("map_inhg", r.map_inhg.into()),
            ("boost_duty", r.boost_duty.into()),
            // null where [readings] declares no ratio learning; a gear not yet learned is null.
            ("ratio_learning", self.ratio_learning().map(|l| map([("gears", l.gears.into()), ("factor", l.factor.into()), ("kept", l.kept.into())])).into()),
        ]))
    }

    /// Decoded STO blocks; none without a self-test profile.
    // Gate: CONSUMERS[self_test] "session sto_blocks".
    fn sto_blocks(&mut self) -> Vec<StoBlock> {
        let Some(line) = self.sto_line() else { return Vec::new() };
        let order = self.image().and_then(Image::profile).and_then(|p| p.self_test.as_ref()).map_or([1, 2, 3], |t| t.fast_digit_order);
        let st = self.st_mut();
        harvest(st, Some(line));
        sto_blocks(st, line, order)
    }

    fn codes_cmd(&mut self) -> Response {
        // Gate: CONSUMERS[self_test] "session codes".
        self.need(Capability::SelfTest, "codes", "")?;
        let blocks: Vec<Value> = self
            .sto_blocks()
            .into_iter()
            .map(|b| {
                // The separator (the first 10, a single pulse) is not a code.
                let sep = b.codes.iter().position(|&c| c == 10);
                let texts = b.codes.iter().enumerate().map(|(i, c)| if Some(i) == sep { Value::Null } else { self.code_text(&c.to_string()).map(|t| t.text.to_string()).into() }).collect();
                map([
                    ("class", format!("{:?}", b.class).to_lowercase().into()),
                    ("start_s", b.start.into()),
                    ("end_s", b.end.into()),
                    ("pulses", b.pulses.into()),
                    ("codes", b.codes.clone().into()),
                    // Each code's description, or null (the separator and unknown codes).
                    ("texts", Value::List(texts)),
                ])
            })
            .collect();
        Ok(map([("blocks", Value::List(blocks))]))
    }

    /// The `stored_codes` command: the codes the strategy keeps in RAM, by its ledger's code table
    /// (EEC-V V4f).
    // Gate: CONSUMERS[obd] "session stored_codes".
    fn stored_codes_cmd(&self) -> Result<Value, SessionError> {
        let codes = self.stored_codes().ok_or(SessionError::Lacks { what: "stored_codes", cap: Capability::Obd })?;
        let list = codes
            .into_iter()
            .map(|c| {
                let text = self.code_text(&c.code).map(|t| t.text.to_string());
                map([("index", c.index.into()), ("code", c.code.into()), ("text", text.into())])
            })
            .collect();
        Ok(map([("codes", Value::List(list))]))
    }

    /// The human description of `code` (written as the strategy's codes are: `112`, `P0340`) from
    /// its ledger's `[codes]`: its own entry, else its families in order. `None` where no source
    /// gives one (the code shows bare).
    pub fn code_text(&self, code: &str) -> Option<crate::codes::CodeText> {
        self.image()?.codes.text(code)
    }

    /// Family files the ledger names that did not load.
    pub fn code_file_errors(&self) -> &[crate::codes::CodeFileError] {
        self.image().map_or(&[], |i| &i.codes_errors)
    }

    /// Every code the strategy's code table holds (`[self_test] code_table`, read from the image),
    /// stored or not; `None` where the ledger names no table.
    pub fn code_table(&self) -> Option<Vec<crate::ledger::StoredCode>> {
        let Loaded { image, state } = self.loaded.as_ref()?;
        Some(image.ledger.as_ref()?.profile.code_table.as_ref()?.table_codes(&state.cpu))
    }

    /// The codes the strategy keeps in RAM, read through its ledger's `[self_test]` code table;
    /// `None` without the `obd` capability. An unpowered module keeps its KAM, so they are read
    /// whatever the key.
    pub fn stored_codes(&self) -> Option<Vec<crate::ledger::StoredCode>> {
        let Loaded { image, state } = self.loaded.as_ref()?;
        let obd = image.ledger.as_ref().filter(|l| l.profile.has(Capability::Obd))?.profile.obd.as_ref()?;
        Some(obd.read(&state.cpu))
    }

    // -------------------------------------------------------------------------- routines

    fn routine(&mut self, source: RoutineSource, max_seconds: Option<f64>) -> Response {
        let text = match source {
            RoutineSource::Text(t) => t,
            RoutineSource::Builtin(name) => {
                let file = if name.ends_with(".routine") { name.clone() } else { format!("{name}.routine") };
                let found = routine::BUILTIN.iter().find(|(f, _)| *f == file).map(|(_, t)| t.to_string());
                found.ok_or_else(|| {
                    let names: Vec<&str> = routine::BUILTIN.iter().map(|(f, _)| f.trim_end_matches(".routine")).collect();
                    format!("no built-in routine '{name}' (have: {})", names.join(", "))
                })?
            }
        };
        let r = routine::parse(&text).map_err(|e| format!("routine {e}"))?;
        let max_s = max_seconds.unwrap_or(DEFAULT_ROUTINE_SECONDS);
        check(max_s.is_finite() && max_s > 0.0 && max_s <= MAX_RUN_SECONDS, || format!("max_seconds must be more than 0 and at most {MAX_RUN_SECONDS}"))?;
        let t0 = self.now_s();
        let end = t0 + max_s;
        let mut run = RoutineRun::new(r);
        // On the routine grid, as the UI runs it: poll at the start, then at every grid point.
        let mut clock = RoutineClock::new(self.st().cpu.states_per_second());
        self.poll_routine(&mut run, &mut clock);
        while run.is_running() && self.now_s() < end {
            let now = self.grid_states();
            let step = routine_poll_states(self.st().cpu.states_per_second());
            let at = self.st().cpu.states + clock.slice(now, step);
            self.advance(RunLimit { end: Some(at), ..RunLimit::default() });
            self.poll_routine(&mut run, &mut clock);
        }
        if run.is_running() {
            run.end(self, RunStatus::Aborted(format!("did not finish within {max_s} s")));
        }
        self.routine_now = None;
        let (status, reason) = match &run.status {
            RunStatus::Finished => ("finished", Value::Null),
            RunStatus::Aborted(why) => ("aborted", why.clone().into()),
            RunStatus::Running => ("running", Value::Null),
        };
        let log: Vec<Value> = run
            .log
            .iter()
            .map(|l| {
                let kind = match l.kind {
                    LogKind::Step => "step",
                    LogKind::Info => "info",
                    LogKind::Pass => "pass",
                    LogKind::Fail => "fail",
                };
                map([("t", l.t.into()), ("line", l.line.into()), ("kind", kind.into()), ("text", l.text.clone().into())])
            })
            .collect();
        Ok(map([
            ("name", run.routine.name.clone().into()),
            ("status", status.into()),
            ("reason", reason),
            ("passed", run.passed.into()),
            ("failed", run.failed.into()),
            ("seconds", (self.now_s() - t0).into()),
            ("log", Value::List(log)),
        ]))
    }
}

/// Routines drive the session through the same paths as the commands.
impl RoutineHost for Session {
    fn add_fault(&mut self, spec: &crate::faults::FaultSpec) -> Result<(crate::faults::FaultId, String), String> {
        if self.loaded.is_none() {
            return Err(NO_IMAGE.into());
        }
        let f = self.add_fault_spec(spec).map_err(|e| match e {
            SessionError::Fault(e) => e.to_string(),
            e => e.to_string(),
        })?;
        Ok((f.id, format!("{} {}: {} reads {}", f.target, f.kind.name(), crate::faults::input_name(f.input), f.counts)))
    }
    fn clear_faults(&mut self, which: &crate::faults::Clear) -> Vec<crate::faults::FaultId> {
        if self.loaded.is_none() {
            return Vec::new();
        }
        self.clear_fault_ids(which)
    }
    fn fault_codes(&self) -> Vec<(String, Option<String>)> {
        if self.loaded.is_none() {
            return Vec::new();
        }
        self.active_fault_codes()
    }
    fn scan_start(&mut self, request: ScanRequest) -> Result<(), String> {
        Session::scan_start(self, request).map_err(|e| e.to_string())
    }
    fn scan_state(&self) -> Option<ScanState> {
        Some(Session::scan_state(self))
    }
    fn scan_codes_link(&self) -> Option<LinkKind> {
        self.scan_links().into_iter().find(|o| o.offers(ScanOp::Codes).is_ok()).map(|o| o.kind)
    }
    /// The grid point the routine is polled at, while one runs; else now.
    fn now_s(&self) -> f64 {
        match (self.routine_now, self.state()) {
            (Some(point), Some(st)) => point as f64 / st.cpu.states_per_second() as f64,
            _ => Session::now_s(self),
        }
    }
    fn poll_slack_s(&self) -> f64 {
        ROUTINE_POLL_SLACK_S
    }
    fn scp_send(&mut self, request: &crate::scp::Request) -> Result<(), String> {
        Session::scp_send(self, request).map_err(String::from)
    }
    fn scp_exchange(&self) -> Option<crate::scp::Exchange> {
        Session::scp_exchange(self)
    }
    fn stop_hlos_writes(&mut self, on: bool) -> Result<bool, String> {
        let was = self.cpu().and_then(|c| c.bus.x65.as_deref()).is_some_and(|x| x.hlos.writes_stopped);
        Session::stop_hlos_writes(self, on)?;
        Ok(was)
    }
    fn engine(&mut self) -> Option<&mut EngineSim> {
        match &mut self.loaded.as_mut()?.state.plant {
            Plant::Engine(e) => Some(e),
            _ => None,
        }
    }
    // Gate: CONSUMERS[dashboard] "RoutineHost::readings".
    fn readings(&self) -> Option<DashboardReadings> {
        let Loaded { image, state } = self.loaded.as_ref()?;
        let d = image.profile()?.dashboard.as_ref()?;
        // An unpowered module has no readings (its RAM is lost), not zeros.
        Some(state).filter(|s| s.power.module_on()).map(|s| DashboardReadings::read_with(d, image.phase_profile.as_ref().ok(), &s.cpu))
    }
    fn idle_rpm(&self) -> Option<f64> {
        let Loaded { image, state } = self.loaded.as_ref()?;
        let e = image.profile()?.idle_rpm.as_ref()?;
        state.power.module_on().then(|| crate::ledger::read_ram(e, &state.cpu))
    }
    // Gate: CONSUMERS[self_test] "RoutineHost::set_sti": a no-op without a self-test profile.
    fn set_sti(&mut self, grounded: bool) {
        let Some(Loaded { image, state: st }) = self.loaded.as_mut() else { return };
        let Some(t) = image.profile().and_then(|p| p.self_test.as_ref()) else { return };
        st.inputs.hsi = t.apply_sti(&mut st.cpu.bus.periph, st.inputs.hsi, grounded);
        st.inputs.ad_hold = st.cpu.bus.periph.ad_hold;
        st.inputs.sti_grounded = grounded;
        apply_inputs(st);
    }
    // Gate: CONSUMERS[key_cycle] "RoutineHost::key_cycle" (through the session key_cycle gate).
    fn key_cycle(&mut self) -> Result<(), String> {
        if self.loaded.is_none() {
            return Err(NO_IMAGE.into());
        }
        Session::key_cycle(self)
    }
    // Gate: CONSUMERS[self_test] "RoutineHost::codes" (through sto_blocks).
    fn codes(&mut self) -> Vec<StoBlock> {
        if self.loaded.is_none() {
            return Vec::new();
        }
        self.sto_blocks()
    }
    // Gate: CONSUMERS[self_test] "RoutineHost::self_test_prompt".
    fn self_test_prompt(&self) -> Option<crate::ledger::SelfTestPrompt> {
        self.image()?.profile()?.self_test.as_ref()?.prompt
    }
    fn koer_switches(&self) -> Vec<crate::ledger::DriverControl> {
        self.image().and_then(|i| i.profile()).map_or_else(Vec::new, |p| p.koer_switches.clone())
    }
    /// The operator works a driver's control: on the engine plant through its controls (the
    /// switch input follows them); on the bench, or with no plant, by closing or opening the
    /// switch input that `[plant.inputs] switches` maps to it, as the switch does on a harness.
    // Gate: CONSUMERS[engine] "RoutineHost::work_control" (the switches the engine profile maps).
    fn work_control(&mut self, control: crate::ledger::DriverControl, on: bool) -> Result<(), String> {
        let Some(Loaded { image, state: st }) = self.loaded.as_mut() else { return Err(NO_IMAGE.into()) };
        if let Plant::Engine(e) = &mut st.plant {
            e.work_control(control, on);
            return Ok(());
        }
        let pins: Vec<crate::ledger::Pin> = image.profile().and_then(|p| p.engine.as_ref()).map_or_else(Vec::new, |e| e.inputs.switches.iter().filter(|&&(_, c)| c == control).map(|&(p, _)| p).collect());
        if pins.is_empty() {
            return Err(format!("{}: [plant.inputs] switches maps no input to it", control.name()));
        }
        for pin in pins {
            match (pin, &mut st.plant) {
                // An HSI line: the bench holds it at the switch's level (ahead of its rest-low
                // hold); with no plant it is the line's level entry, which the inputs keep.
                (crate::ledger::Pin::Hsi(n), Plant::Bench(b)) => b.work_line(1 << n, on),
                (crate::ledger::Pin::Hsi(n), _) => st.inputs.hsi = st.inputs.hsi & !(1 << n) | u8::from(on) << n,
                _ => {}
            }
            crate::engine::switch_on(&mut st.cpu, pin, on);
        }
        Ok(())
    }
    /// Turn the key through the one apply point ([`power::apply_key`]), then do the host's
    /// housekeeping for the power edge it made (on the On edge: the output history, lookups and
    /// inputs restart, and the plant lines up its output bookkeeping again). Off and Acc power the
    /// module off, so they need the key-cycle profile's Keep-Alive Memory range. The `key`
    /// command and routines both come here.
    // Gate: CONSUMERS[key_cycle] "RoutineHost::set_key" (Off and Acc only; On and Start need no KAM).
    fn set_key(&mut self, position: KeyPosition, release: Release) -> Result<(), String> {
        if self.loaded.is_none() {
            return Err(NO_IMAGE.into());
        }
        if !position.vpwr() {
            self.need(Capability::KeyCycle, "key", "; use reset")?;
        }
        let st = self.st_mut();
        let applied = power::apply_key(&mut st.power, Some(&mut st.plant), &mut st.cpu, &KeyCommand { position, release })?;
        if applied.edge == Some(PowerEdge::On) {
            after_power(st);
            st.plant.power_on(&mut st.cpu);
        } else if matches!(applied.edge, Some(PowerEdge::Off(_))) {
            st.stop_feedback();
        }
        Ok(())
    }
    /// The start phase now: from the strategy's RAM through the ledger's phase profile, else the
    /// engine plant's mode, else the module's power alone.
    // Gate: CONSUMERS[phase] "RoutineHost::phase" (Estimated without it).
    fn phase(&self) -> Option<PhaseReadout> {
        let Loaded { image: img, state: st } = self.loaded.as_ref()?;
        Some(phase::read(img.phase_profile.as_ref().ok(), &st.cpu, &st.power, st.plant.engine()))
    }
    /// The phase changes the session keeps, across power cycles, as (emulated seconds, phase).
    fn phase_history(&self) -> Vec<(f64, StartPhase)> {
        self.state().map_or_else(Vec::new, |st| st.phase.all(st.cpu.states_per_second()))
    }
}

#[cfg(test)]
mod tests;

/// Ascending addresses as their runs of consecutive values, each (first, last).
fn runs(addrs: &[u16]) -> Vec<(u16, u16)> {
    let mut out: Vec<(u16, u16)> = Vec::new();
    for &a in addrs {
        match out.last_mut() {
            Some((_, last)) if a.checked_sub(1) == Some(*last) => *last = a,
            _ => out.push((a, a)),
        }
    }
    out
}
